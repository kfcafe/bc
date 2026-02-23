use anyhow::Result;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const IPC_PATH: &str = "/tmp/bc-mpv.sock";

pub struct NowPlaying {
    pub title: Option<String>,
    pub position: Option<f64>,
    pub duration: Option<f64>,
    pub paused: bool,
}

pub struct Player {
    process: Option<Child>,
}

impl Player {
    pub fn new() -> Self {
        Self { process: None }
    }

    pub fn is_mpv_available() -> bool {
        Command::new("which")
            .arg("mpv")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    pub fn play(&mut self, url: &str, title: Option<&str>) -> Result<()> {
        if !Self::is_mpv_available() {
            anyhow::bail!("mpv not found — install from https://mpv.io");
        }

        self.stop().ok();
        let _ = std::fs::remove_file(IPC_PATH);

        let mut args = vec![
            "--no-video".to_string(),
            format!("--input-ipc-server={}", IPC_PATH),
            "--really-quiet".to_string(),
        ];
        if let Some(t) = title {
            args.push(format!("--title={}", t));
        }
        args.push(url.to_string());

        let child = Command::new("mpv")
            .args(&args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        self.process = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) -> Result<()> {
        if let Some(ref mut child) = self.process {
            let _ = send_ipc_command(&serde_json::json!({"command": ["quit"]}));
            let _ = child.kill();
            let _ = child.wait();
            self.process = None;
        }
        let _ = std::fs::remove_file(IPC_PATH);
        Ok(())
    }

    pub fn pause(&self) -> Result<()> {
        send_ipc_command(&serde_json::json!({"command": ["set_property", "pause", true]}))?;
        Ok(())
    }

    pub fn resume(&self) -> Result<()> {
        send_ipc_command(&serde_json::json!({"command": ["set_property", "pause", false]}))?;
        Ok(())
    }

    /// Fetch all playback properties in a single IPC connection (instead of 4).
    pub fn get_now_playing(&self) -> Option<NowPlaying> {
        if self.process.is_none() {
            return None;
        }
        let props = ["media-title", "time-pos", "duration", "pause"];
        let results = batch_get_properties(&props).ok()?;

        let title = results
            .get(0)
            .and_then(|v| v.as_ref())
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let position = results
            .get(1)
            .and_then(|v| v.as_ref())
            .and_then(|v| v.as_f64());
        let duration = results
            .get(2)
            .and_then(|v| v.as_ref())
            .and_then(|v| v.as_f64());
        let paused = results
            .get(3)
            .and_then(|v| v.as_ref())
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        Some(NowPlaying {
            title,
            position,
            duration,
            paused,
        })
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop().ok();
    }
}

/// Open one connection, send multiple get_property commands, and read all responses.
fn batch_get_properties(properties: &[&str]) -> Result<Vec<Option<serde_json::Value>>> {
    let mut stream = UnixStream::connect(IPC_PATH)?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;

    // Write all commands on one connection
    for prop in properties {
        let cmd = serde_json::json!({"command": ["get_property", prop]});
        let mut msg = serde_json::to_string(&cmd)?;
        msg.push('\n');
        stream.write_all(msg.as_bytes())?;
    }

    // Read all responses
    let reader = BufReader::new(&stream);
    let mut results = Vec::new();
    for line in reader.lines() {
        let line = line?;
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&line) {
            if parsed.get("data").is_some() || parsed.get("error").is_some() {
                results.push(parsed.get("data").cloned());
            }
        }
        if results.len() >= properties.len() {
            break;
        }
    }
    Ok(results)
}

fn send_ipc_command(cmd: &serde_json::Value) -> Result<serde_json::Value> {
    let mut stream = UnixStream::connect(IPC_PATH)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;

    let mut msg = serde_json::to_string(cmd)?;
    msg.push('\n');
    stream.write_all(msg.as_bytes())?;

    let reader = BufReader::new(&stream);
    for line in reader.lines() {
        let line = line?;
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&line) {
            if parsed.get("data").is_some() || parsed.get("error").is_some() {
                return Ok(parsed);
            }
        }
    }
    anyhow::bail!("No response from mpv")
}
