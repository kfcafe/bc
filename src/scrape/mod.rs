pub mod search;
pub mod album;
pub mod track;
pub mod artist;
pub mod discover;
pub mod daily;
pub mod fan;
pub mod tag;
pub mod download;

use std::sync::LazyLock;

use scraper::{Html, Selector};

// Cached selectors for commonly used fixed CSS queries
static LD_JSON_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("script[type='application/ld+json']").unwrap()
});

static DATA_TRALBUM_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("script[data-tralbum]").unwrap()
});

static DATA_BAND_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("script[data-band]").unwrap()
});

static DATA_BLOB_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("script[data-blob]").unwrap()
});

/// Extract text from first element matching CSS selector.
/// Uses dynamic selector strings — not cached since they vary per call.
pub fn select_text(html: &Html, selector_str: &str) -> Option<String> {
    let selector = Selector::parse(selector_str).ok()?;
    html.select(&selector)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Extract attribute value from first matching element.
/// Uses dynamic selector strings — not cached since they vary per call.
pub fn select_attr(html: &Html, selector_str: &str, attr: &str) -> Option<String> {
    let selector = Selector::parse(selector_str).ok()?;
    html.select(&selector)
        .next()
        .and_then(|el| el.value().attr(attr).map(|s| s.to_string()))
}

/// Extract JSON from a script tag attribute (e.g. data-tralbum, data-band, data-blob).
/// Uses cached selectors for the three common attributes, falls back to dynamic parsing.
pub fn extract_json_attr(html: &Html, attr: &str) -> Option<serde_json::Value> {
    let selector: &Selector = match attr {
        "data-tralbum" => &DATA_TRALBUM_SELECTOR,
        "data-band" => &DATA_BAND_SELECTOR,
        "data-blob" => &DATA_BLOB_SELECTOR,
        _ => {
            let selector_str = format!("script[{}]", attr);
            let sel = Selector::parse(&selector_str).ok()?;
            let raw = html.select(&sel).next()?.value().attr(attr)?;
            let decoded = html_escape::decode_html_entities(raw);
            return serde_json::from_str(&decoded).ok();
        }
    };
    let raw = html.select(selector).next()?.value().attr(attr)?;
    let decoded = html_escape::decode_html_entities(raw);
    serde_json::from_str(&decoded).ok()
}

/// Extract JSON from `<script type="application/ld+json">`.
/// Uses a cached selector since the query is always the same.
pub fn extract_ld_json(html: &Html) -> Option<serde_json::Value> {
    let text: String = html.select(&LD_JSON_SELECTOR).next()?.text().collect();
    serde_json::from_str(text.trim()).ok()
}
