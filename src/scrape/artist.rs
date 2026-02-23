use std::sync::LazyLock;

use anyhow::Result;
use scraper::{Html, Selector};

use crate::client::BandcampClient;
use crate::scrape::{extract_json_attr, select_text};
use crate::types::{ArtistInfo, DiscographyItem};

// Cached selectors for discography parsing
static MUSIC_GRID_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("#music-grid li, .music-grid li, ol[data-initial-values] li").unwrap()
});
static DISC_TITLE_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("p.title, .title").unwrap());
static DISC_LINK_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("a").unwrap());
static DISC_IMG_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("img").unwrap());

pub async fn get_artist_info(client: &BandcampClient, url: &str) -> Result<ArtistInfo> {
    let html_str = client.get(url).await?;

    // Parse in a block so `document` (non-Send) is dropped before any further .await
    let (name, location, description, image_url, discography, needs_music_page) = {
        let document = Html::parse_document(&html_str);

        let band_data = extract_json_attr(&document, "data-band");

        let name = band_data
            .as_ref()
            .and_then(|d| d["name"].as_str().map(|s| s.to_string()))
            .or_else(|| select_text(&document, "#band-name-location .title"))
            .unwrap_or_else(|| "Unknown".to_string());

        let location = select_text(&document, "#band-name-location .location");
        let description = select_text(&document, "p.bio-text");
        let image_url = crate::scrape::select_attr(&document, ".band-photo", "src");

        let discography = parse_discography(&document, url);
        let needs_music = discography.is_empty();

        (name, location, description, image_url, discography, needs_music)
    };

    // If no discography found, try the /music page (document is dropped so this .await is safe)
    let discography = if needs_music_page {
        let music_url = format!("{}/music", url.trim_end_matches('/'));
        if let Ok(music_html) = client.get(&music_url).await {
            let music_doc = Html::parse_document(&music_html);
            let result = parse_discography(&music_doc, url);
            if result.is_empty() { discography } else { result }
        } else {
            discography
        }
    } else {
        discography
    };

    Ok(ArtistInfo {
        name,
        url: url.to_string(),
        location,
        description,
        image_url,
        discography,
    })
}

pub async fn get_discography(client: &BandcampClient, url: &str) -> Result<Vec<DiscographyItem>> {
    let info = get_artist_info(client, url).await?;
    Ok(info.discography)
}

fn parse_discography(document: &Html, base_url: &str) -> Vec<DiscographyItem> {
    let mut items = Vec::new();
    let base = base_url.trim_end_matches('/');

    // Try #music-grid first
    for li in document.select(&MUSIC_GRID_SEL) {
        let title = li
            .select(&DISC_TITLE_SEL)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        if title.is_empty() {
            continue;
        }

        let href = li
            .select(&DISC_LINK_SEL)
            .next()
            .and_then(|e| e.value().attr("href"))
            .unwrap_or("");

        let url = if href.starts_with("http") {
            href.to_string()
        } else {
            format!("{}{}", base, href)
        };

        let item_type = if href.contains("/track/") {
            "track"
        } else {
            "album"
        }
        .to_string();

        let image_url = li
            .select(&DISC_IMG_SEL)
            .next()
            .and_then(|e| e.value().attr("src").or_else(|| e.value().attr("data-original")))
            .map(|s| s.to_string());

        items.push(DiscographyItem {
            name: title,
            url,
            item_type,
            image_url,
        });
    }

    items
}
