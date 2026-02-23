use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BcConfig {
    pub cookie: Option<String>,
    pub player: Option<String>,
    pub download_dir: Option<String>,
}

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bc")
        .join("config.toml")
}

pub fn load_config() -> BcConfig {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(contents) => toml::from_str(&contents).unwrap_or_default(),
        Err(_) => BcConfig::default(),
    }
}

pub fn save_config(config: &BcConfig) -> Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let contents = toml::to_string_pretty(config)?;
    fs::write(&path, contents)?;
    Ok(())
}

pub fn get_cookie() -> Option<String> {
    load_config().cookie
}

pub fn set_cookie(cookie: &str) -> Result<()> {
    let mut config = load_config();
    config.cookie = Some(cookie.to_string());
    save_config(&config)
}

pub fn clear_cookie() -> Result<()> {
    let mut config = load_config();
    config.cookie = None;
    save_config(&config)
}

pub fn get_download_dir() -> PathBuf {
    load_config()
        .download_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::audio_dir()
                .unwrap_or_else(|| {
                    dirs::home_dir().unwrap_or_default().join("Music")
                })
                .join("bc")
        })
}
