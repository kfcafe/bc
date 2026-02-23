use anyhow::{Context, Result};
use scraper::Html;

use crate::client::BandcampClient;
use crate::scrape::extract_json_attr;
use crate::types::{Album, ArtistRef, FanInfo};

pub async fn get_fan_info(client: &BandcampClient, username: Option<&str>) -> Result<FanInfo> {
    let url = match username {
        Some(u) => format!("https://bandcamp.com/{}", u),
        None => "https://bandcamp.com/me".to_string(),
    };
    let html_str = client.get(&url).await?;
    let document = Html::parse_document(&html_str);

    let blob = extract_json_attr(&document, "data-blob")
        .context("No data-blob on fan page")?;

    let fan_data = &blob["fan_data"];
    let name = fan_data["name"].as_str().unwrap_or("Unknown").to_string();
    let fan_url = fan_data["url"].as_str().unwrap_or(&url).to_string();
    let image_url = fan_data["photo"].as_str().map(|s| s.to_string());

    Ok(FanInfo {
        name,
        url: fan_url,
        image_url,
    })
}

pub async fn get_collection(client: &BandcampClient) -> Result<Vec<Album>> {
    let html_str = client.get("https://bandcamp.com/me").await?;
    let document = Html::parse_document(&html_str);

    let blob = extract_json_attr(&document, "data-blob")
        .context("No data-blob on collection page")?;

    parse_fan_items(&blob["collection_data"]["redownload_urls"])
}

pub async fn get_wishlist(client: &BandcampClient) -> Result<Vec<Album>> {
    let html_str = client.get("https://bandcamp.com/me").await?;
    let document = Html::parse_document(&html_str);

    let blob = extract_json_attr(&document, "data-blob")
        .context("No data-blob on wishlist page")?;

    parse_fan_items(&blob["wishlist_data"]["items"])
}

fn parse_fan_items(items: &serde_json::Value) -> Result<Vec<Album>> {
    let mut albums = Vec::new();

    let item_list = if let Some(arr) = items.as_array() {
        arr.clone()
    } else if let Some(obj) = items.as_object() {
        obj.values().cloned().collect()
    } else {
        return Ok(albums);
    };

    for item in &item_list {
        let name = item["item_title"]
            .as_str()
            .or_else(|| item["album_title"].as_str())
            .unwrap_or("Unknown")
            .to_string();

        let url = item["item_url"]
            .as_str()
            .or_else(|| item["url"].as_str())
            .unwrap_or("")
            .to_string();

        let artist_name = item["band_name"]
            .as_str()
            .or_else(|| item["artist_name"].as_str())
            .unwrap_or("Unknown")
            .to_string();

        let image_url = item["item_art_url"]
            .as_str()
            .or_else(|| item["art_url"].as_str())
            .map(|s| s.to_string());

        albums.push(Album {
            id: item["item_id"].as_u64().or_else(|| item["id"].as_u64()),
            name,
            url,
            artist: ArtistRef {
                name: artist_name,
                url: None,
            },
            tracks: vec![],
            release_date: None,
            description: None,
            tags: vec![],
            image_url,
            label: None,
            publisher: None,
            price: None,
            minimum_price: None,
            is_purchasable: false,
            is_free: false,
            free_download_url: None,
            is_purchased: None,
            currency: None,
        });
    }

    Ok(albums)
}
