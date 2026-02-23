use anyhow::{Context, Result};
use scraper::Html;

use crate::client::BandcampClient;
use crate::scrape::extract_json_attr;
use crate::types::{Album, ArtistRef, DiscoverOptions, DiscoverParams, DiscoverResult, NameValue};

const DISCOVER_API: &str = "https://bandcamp.com/api/discover/1/discover_web";
const DISCOVER_PAGE: &str = "https://bandcamp.com/discover";

pub async fn discover(client: &BandcampClient, params: &DiscoverParams) -> Result<DiscoverResult> {
    let mut tag_names: Vec<String> = Vec::new();
    if let Some(ref genre) = params.genre {
        tag_names.push(genre.clone());
    }
    tag_names.extend(params.custom_tags.iter().cloned());

    let payload = serde_json::json!({
        "category_id": params.category.unwrap_or(0),
        "cursor": "*",
        "geoname_id": params.location.unwrap_or(0),
        "include_result_types": ["a", "s"],
        "size": params.size.unwrap_or(20),
        "slice": params.sort_by.as_deref().unwrap_or("top"),
        "tag_norm_names": tag_names,
        "time_facet_id": serde_json::Value::Null,
    });

    let resp = client.post_json(DISCOVER_API, &payload).await?;
    let json: serde_json::Value =
        serde_json::from_str(&resp).context("Failed to parse discover response")?;

    let mut items = Vec::new();
    if let Some(results) = json["results"].as_array() {
        for r in results {
            let name = r["title"].as_str().unwrap_or("Unknown").to_string();
            let url = r["item_url"].as_str().unwrap_or("").to_string();
            let artist_name = r["band_name"].as_str().unwrap_or("Unknown").to_string();
            let band_url = r["band_url"].as_str().map(|s| s.to_string());

            // Build image URL from image_id
            let image_url = r["primary_image"]["image_id"]
                .as_u64()
                .map(|id| format!("https://f4.bcbits.com/img/a{}_16.jpg", id));

            let location = r["band_location"].as_str().unwrap_or("").to_string();

            items.push(Album {
                id: r["item_id"].as_u64(),
                name,
                url,
                artist: ArtistRef {
                    name: artist_name,
                    url: band_url,
                },
                tracks: vec![],
                release_date: r["release_date"].as_str().map(|s| s.to_string()),
                description: None,
                tags: if location.is_empty() {
                    vec![]
                } else {
                    vec![location]
                },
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
    }

    let total = json["result_count"].as_u64().unwrap_or(0) as u32;
    Ok(DiscoverResult { items, total })
}

pub async fn get_discover_options(client: &BandcampClient) -> Result<DiscoverOptions> {
    let html_str = client.get(DISCOVER_PAGE).await?;
    let document = Html::parse_document(&html_str);

    let blob = extract_json_attr(&document, "data-blob")
        .context("No data-blob found on discover page")?;

    let mut genres = Vec::new();
    if let Some(genre_arr) = blob["signup_data"]["genres"].as_array() {
        for g in genre_arr {
            if let (Some(name), Some(value)) = (g["name"].as_str(), g["norm_name"].as_str()) {
                genres.push(NameValue {
                    name: name.to_string(),
                    value: value.to_string(),
                });
            }
        }
    }

    let categories = vec![
        NameValue { name: "Any".to_string(), value: 0 },
        NameValue { name: "Digital".to_string(), value: 1 },
        NameValue { name: "Vinyl".to_string(), value: 2 },
        NameValue { name: "CD".to_string(), value: 3 },
        NameValue { name: "Cassette".to_string(), value: 4 },
    ];

    let sort_bys = vec![
        NameValue { name: "Top".to_string(), value: "top".to_string() },
        NameValue { name: "New".to_string(), value: "new".to_string() },
        NameValue { name: "Surprise Me".to_string(), value: "rec".to_string() },
    ];

    Ok(DiscoverOptions {
        genres,
        categories,
        sort_bys,
    })
}
