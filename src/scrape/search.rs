use anyhow::Result;
use scraper::{Html, Selector};

use crate::client::BandcampClient;
use crate::types::{SearchResult, SearchResults};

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

    let result_sel = Selector::parse("li.searchresult").unwrap();
    let itemtype_sel = Selector::parse(".result-info .itemtype").unwrap();
    let heading_sel = Selector::parse(".result-info .heading a").unwrap();
    let itemurl_sel = Selector::parse(".result-info .itemurl").unwrap();
    let subhead_sel = Selector::parse(".result-info .subhead").unwrap();
    let genre_sel = Selector::parse(".result-info .genre").unwrap();
    let tags_sel = Selector::parse(".result-info .tags").unwrap();
    let released_sel = Selector::parse(".result-info .released").unwrap();
    let img_sel = Selector::parse(".art img").unwrap();

    let mut items = Vec::new();

    for result in document.select(&result_sel) {
        let result_type = result
            .select(&itemtype_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_lowercase())
            .unwrap_or_default();

        let name = result
            .select(&heading_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let url = result
            .select(&itemurl_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        if name.is_empty() || url.is_empty() {
            continue;
        }

        let subhead = result
            .select(&subhead_sel)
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
            .select(&genre_sel)
            .next()
            .and_then(|e| {
                let t = e.text().collect::<String>();
                t.find("genre: ").map(|i| t[i + 7..].trim().to_string())
            });

        let tags = result
            .select(&tags_sel)
            .next()
            .and_then(|e| {
                let t = e.text().collect::<String>();
                t.find("tags:").map(|i| t[i + 5..].trim().replace('\n', " ").split_whitespace().collect::<Vec<_>>().join(" "))
            });

        let release_date = result
            .select(&released_sel)
            .next()
            .and_then(|e| {
                let t = e.text().collect::<String>();
                t.find("released ").map(|i| t[i + 9..].trim().to_string())
            });

        let image_url = result
            .select(&img_sel)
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
    let pagenum_sel = Selector::parse(".pagelist .pagenum").unwrap();
    let total_pages = document
        .select(&pagenum_sel)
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
