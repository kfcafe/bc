use std::sync::LazyLock;

use anyhow::Result;
use scraper::{Html, Selector};

use crate::client::BandcampClient;
use crate::types::{SearchResult, SearchResults};

// Cached selectors for search result parsing
static RESULT_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("li.searchresult").unwrap());
static ITEMTYPE_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .itemtype").unwrap());
static HEADING_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .heading a").unwrap());
static ITEMURL_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .itemurl").unwrap());
static SUBHEAD_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .subhead").unwrap());
static GENRE_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .genre").unwrap());
static TAGS_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .tags").unwrap());
static RELEASED_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".result-info .released").unwrap());
static IMG_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".art img").unwrap());
static PAGENUM_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".pagelist .pagenum").unwrap());

pub async fn search(
    client: &BandcampClient,
    query: &str,
    item_type: &str,
    page: u32,
) -> Result<SearchResults> {
    // item_type: "" (all), "a" (album), "t" (track), "b" (artist/label), "f" (fan)
    let type_param = match item_type {
        "album" => "a",
        "track" => "t",
        "artist" => "b",
        "fan" => "f",
        _ => "",
    };
    let url = format!(
        "https://bandcamp.com/search?q={}&item_type={}&page={}",
        urlencoded(query),
        type_param,
        page
    );
    let html_str = client.get(&url).await?;
    let document = Html::parse_document(&html_str);

    let mut items = Vec::new();

    for result in document.select(&RESULT_SEL) {
        let result_type = result
            .select(&ITEMTYPE_SEL)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_lowercase())
            .unwrap_or_default();

        let name = result
            .select(&HEADING_SEL)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let url = result
            .select(&ITEMURL_SEL)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        if name.is_empty() || url.is_empty() {
            continue;
        }

        let subhead = result
            .select(&SUBHEAD_SEL)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());

        let (artist, location, album_name) = match result_type.as_str() {
            "artist" | "label" => (None, subhead.clone(), None),
            "track" => {
                let text = subhead.unwrap_or_default();
                let artist = text
                    .find("by ")
                    .map(|i| text[i + 3..].trim().to_string());
                let album = text
                    .find("from ")
                    .and_then(|i| text[i + 5..].find(" by").map(|j| text[i + 5..i + 5 + j].trim().to_string()));
                (artist, None, album)
            }
            _ => {
                let artist = subhead
                    .as_deref()
                    .and_then(|s| s.find("by ").map(|i| s[i + 3..].trim().to_string()));
                (artist, None, None)
            }
        };

        let genre = result
            .select(&GENRE_SEL)
            .next()
            .and_then(|e| {
                let t = e.text().collect::<String>();
                t.find("genre: ").map(|i| t[i + 7..].trim().to_string())
            });

        let tags = result
            .select(&TAGS_SEL)
            .next()
            .and_then(|e| {
                let t = e.text().collect::<String>();
                t.find("tags:").map(|i| t[i + 5..].trim().replace('\n', " ").split_whitespace().collect::<Vec<_>>().join(" "))
            });

        let release_date = result
            .select(&RELEASED_SEL)
            .next()
            .and_then(|e| {
                let t = e.text().collect::<String>();
                t.find("released ").map(|i| t[i + 9..].trim().to_string())
            });

        let image_url = result
            .select(&IMG_SEL)
            .next()
            .and_then(|e| e.value().attr("src").map(|s| s.to_string()));

        items.push(SearchResult {
            result_type,
            name,
            url,
            image_url,
            artist,
            album: album_name,
            location,
            tags,
            genre,
            release_date,
            num_tracks: None,
        });
    }

    // Total pages
    let total_pages = document
        .select(&PAGENUM_SEL)
        .last()
        .and_then(|e| e.text().collect::<String>().trim().parse::<u32>().ok())
        .unwrap_or(1);

    Ok(SearchResults { items, total_pages })
}

fn urlencoded(s: &str) -> String {
    s.replace(' ', "+")
        .replace('&', "%26")
        .replace('#', "%23")
}
