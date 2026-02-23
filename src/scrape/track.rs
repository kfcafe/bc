use anyhow::{Context, Result};
use scraper::Html;

use crate::client::BandcampClient;
use crate::scrape::{extract_json_attr, extract_ld_json};
use crate::types::{ArtistRef, Track};

pub async fn get_track_info(client: &BandcampClient, url: &str) -> Result<Track> {
    let html_str = client.get(url).await?;
    let document = Html::parse_document(&html_str);

    let basic = extract_ld_json(&document).context("No ld+json data on track page")?;
    let extra = extract_json_attr(&document, "data-tralbum").context("No data-tralbum on track page")?;

    let name = basic["name"].as_str().unwrap_or("Unknown").to_string();
    let track_url = basic["@id"].as_str().unwrap_or(url).to_string();

    let artist_name = basic["byArtist"]["name"]
        .as_str()
        .unwrap_or("Unknown")
        .to_string();
    let artist_url = basic["byArtist"]["@id"].as_str().map(|s| s.to_string());

    // Track info from extra.trackinfo[0]
    let track_info = extra["trackinfo"]
        .as_array()
        .and_then(|arr| arr.first());

    let (id, duration, stream_url, stream_url_hq, position) = if let Some(ti) = track_info {
        (
            ti["track_id"].as_u64().or_else(|| ti["id"].as_u64()),
            ti["duration"].as_f64(),
            ti["file"]["mp3-128"].as_str().map(|s| s.to_string()),
            ti["file"]["mp3-v0"].as_str().map(|s| s.to_string()),
            ti["track_num"].as_u64().map(|n| n as u32),
        )
    } else {
        (None, None, None, None, None)
    };

    Ok(Track {
        id,
        name,
        url: Some(track_url),
        duration,
        stream_url,
        stream_url_hq,
        artist: Some(ArtistRef {
            name: artist_name,
            url: artist_url,
        }),
        position,
    })
}
