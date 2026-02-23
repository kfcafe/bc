pub mod search;
pub mod album;
pub mod track;
pub mod artist;
pub mod discover;
pub mod daily;
pub mod fan;
pub mod tag;
pub mod download;

use scraper::{Html, Selector};

/// Extract text from first element matching CSS selector
pub fn select_text(html: &Html, selector_str: &str) -> Option<String> {
    let selector = Selector::parse(selector_str).ok()?;
    html.select(&selector)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Extract attribute value from first matching element
pub fn select_attr(html: &Html, selector_str: &str, attr: &str) -> Option<String> {
    let selector = Selector::parse(selector_str).ok()?;
    html.select(&selector)
        .next()
        .and_then(|el| el.value().attr(attr).map(|s| s.to_string()))
}

/// Extract JSON from a script tag attribute (e.g. data-tralbum, data-band, data-blob)
pub fn extract_json_attr(html: &Html, attr: &str) -> Option<serde_json::Value> {
    let selector_str = format!("script[{}]", attr);
    let selector = Selector::parse(&selector_str).ok()?;
    let raw = html
        .select(&selector)
        .next()?
        .value()
        .attr(attr)?;
    let decoded = html_escape::decode_html_entities(raw);
    serde_json::from_str(&decoded).ok()
}

/// Extract JSON from <script type="application/ld+json">
pub fn extract_ld_json(html: &Html) -> Option<serde_json::Value> {
    let selector = Selector::parse("script[type='application/ld+json']").ok()?;
    let text: String = html.select(&selector).next()?.text().collect();
    serde_json::from_str(text.trim()).ok()
}
