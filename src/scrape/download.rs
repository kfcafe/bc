use anyhow::{Context, Result};
use scraper::Html;
use std::path::{Path, PathBuf};

use crate::client::BandcampClient;
use crate::scrape::extract_json_attr;

/// Available download formats.
pub const FORMATS: &[&str] = &[
    "flac",
    "mp3-320",
    "mp3-v0",
    "aac-hi",
    "vorbis",
    "alac",
    "wav",
    "aiff-lossless",
];

/// Get the direct download URL for a free album/track.
///
/// Performs the Bandcamp statdownload handshake:
/// 1. Fetch the `freeDownloadPage` URL
/// 2. Extract format-specific URL from the `data-blob` JSON
/// 3. Convert to a statdownload URL and fetch it
/// 4. Parse the response (plain JSON or JS-wrapped) to get the final download URL
/// Parse the download base URL from the free-download page HTML (sync, so `Html` doesn't
/// leak into the async state machine and make the future `!Send`).
fn parse_download_base_url(html_str: &str, format: &str) -> Result<String> {
    let document = Html::parse_document(html_str);
    let blob =
        extract_json_attr(&document, "data-blob").context("No data-blob on download page")?;
    let base_url = blob["digital_items"][0]["downloads"][format]["url"]
        .as_str()
        .with_context(|| format!("Format '{}' not available for this item", format))?
        .to_string();
    Ok(base_url)
}

pub async fn get_free_download_url(
    client: &BandcampClient,
    free_download_page: &str,
    format: &str,
) -> Result<String> {
    // 1. Fetch the download page and extract the format-specific URL.
    let html_str = client.get(free_download_page).await?;
    let stat_base = parse_download_base_url(&html_str, format)?;

    // 4. Convert to statdownload URL
    let stat_url = stat_base.replace("/download/", "/statdownload/");
    let rand = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let stat_url = format!("{}&.rand={}&.vrs=1", stat_url, rand);

    // 5. Fetch statdownload
    let resp = client.get(&stat_url).await?;

    // Try parsing as plain JSON first
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&resp) {
        if let Some(url) = extract_url_from_stat_json(&json) {
            return Ok(url);
        }
    }

    // Response might be JS-wrapped: if(window.Downloads){Downloads.statResult({...})}
    // Extract JSON object from inside the JS wrapper.
    if let Some(start) = resp.find('{') {
        if let Some(end) = resp.rfind('}') {
            let inner = &resp[start..=end];
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(inner) {
                if let Some(url) = extract_url_from_stat_json(&json) {
                    return Ok(url);
                }
            }
        }
    }

    anyhow::bail!("Could not extract download URL from statdownload response")
}

/// Pull a download URL out of a statdownload JSON response.
/// Prefers `download_url` when result is "ok", falls back to `retry_url`.
fn extract_url_from_stat_json(json: &serde_json::Value) -> Option<String> {
    if json["result"] == "ok" {
        if let Some(url) = json["download_url"].as_str() {
            return Some(url.to_string());
        }
    }
    json["retry_url"].as_str().map(|s| s.to_string())
}

/// Download a file from `url` into `output_dir`.
///
/// Uses the `Content-Disposition` header to determine the filename,
/// falling back to `"download.zip"`. Returns the path to the downloaded file.
pub async fn download_file(
    client: &BandcampClient,
    url: &str,
    output_dir: &Path,
) -> Result<PathBuf> {
    let resp = client.get_response(url).await?;

    // Try to extract filename from Content-Disposition header
    let filename = resp
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_disposition_filename)
        .unwrap_or_else(|| "download.zip".to_string());

    let dest = output_dir.join(&filename);
    let bytes = resp.bytes().await?;
    std::fs::write(&dest, &bytes).with_context(|| format!("Failed to write {}", dest.display()))?;
    Ok(dest)
}

/// Parse a filename from a Content-Disposition header value.
/// Handles both `filename="name"` and `filename=name` forms.
fn parse_content_disposition_filename(header: &str) -> Option<String> {
    let needle = "filename=";
    let start = header.find(needle)? + needle.len();
    let rest = &header[start..];
    let name = if rest.starts_with('"') {
        rest[1..].split('"').next()?
    } else {
        rest.split(';').next().unwrap_or(rest).trim()
    };
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}
