use anyhow::{Context, Result};
use scraper::Html;

use crate::client::BandcampClient;
use crate::scrape::{extract_json_attr, extract_ld_json};
use crate::types::{Album, ArtistRef, LabelRef, Track, UserRef};

pub async fn get_album_info(client: &BandcampClient, url: &str) -> Result<Album> {
    let html_str = client.get(url).await?;
    let document = Html::parse_document(&html_str);

    let basic = extract_ld_json(&document).context("No ld+json data found on album page")?;
    let extra =
        extract_json_attr(&document, "data-tralbum").context("No data-tralbum found on album page")?;

    let artist_name = basic["byArtist"]["name"]
        .as_str()
        .unwrap_or("Unknown")
        .to_string();
    let artist_url = basic["byArtist"]["@id"].as_str().map(|s| s.to_string());

    let name = basic["name"].as_str().unwrap_or("Unknown").to_string();
    let album_url = basic["@id"].as_str().unwrap_or(url).to_string();
    let description = basic["description"].as_str().map(|s| s.to_string());
    let image_url = basic["image"].as_str().map(|s| s.to_string());
    let release_date = extra["album_release_date"].as_str().map(|s| s.to_string());
    let id = extra["id"].as_u64();

    let tags = basic["keywords"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    // Label from back-to-label link
    let label = crate::scrape::select_text(&document, ".back-to-label-link .back-link-text")
        .map(|text| {
            // Text is like "Visit Label Name" or has <br> then label name
            let name = text.lines().last().unwrap_or(&text).trim().to_string();
            LabelRef {
                name,
                url: crate::scrape::select_attr(&document, ".back-to-label-link", "href"),
            }
        });

    // Publisher
    let publisher = basic.get("publisher").and_then(|p| {
        Some(UserRef {
            name: p["name"].as_str()?.to_string(),
            url: p["@id"].as_str().map(|s| s.to_string()),
            description: p["description"].as_str().map(|s| s.to_string()),
            image_url: p["image"].as_str().map(|s| s.to_string()),
        })
    });

    // Tracks from extra.trackinfo
    let tracks = extra["trackinfo"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|t| Track {
                    id: t["track_id"].as_u64().or_else(|| t["id"].as_u64()),
                    name: t["title"].as_str().unwrap_or("Untitled").to_string(),
                    url: t["title_link"]
                        .as_str()
                        .map(|link| normalize_url(link, &album_url)),
                    duration: t["duration"].as_f64(),
                    stream_url: t["file"]["mp3-128"].as_str().map(|s| s.to_string()),
                    stream_url_hq: t["file"]["mp3-v0"].as_str().map(|s| s.to_string()),
                    artist: None,
                    position: t["track_num"].as_u64().map(|n| n as u32),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(Album {
        id,
        name,
        url: album_url,
        artist: ArtistRef {
            name: artist_name,
            url: artist_url,
        },
        tracks,
        release_date,
        description,
        tags,
        image_url,
        label,
        publisher,
    })
}

fn normalize_url(path: &str, base: &str) -> String {
    if path.starts_with("http") {
        return path.to_string();
    }
    if let Ok(base_url) = url::Url::parse(base) {
        if let Ok(resolved) = base_url.join(path) {
            return resolved.to_string();
        }
    }
    path.to_string()
}
