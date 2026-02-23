use anyhow::{Context, Result};

use crate::client::BandcampClient;
use crate::types::RelatedTag;

const RELATED_TAGS_URL: &str = "https://bandcamp.com/api/tag_search/2/related_tags";

pub async fn get_related_tags(
    client: &BandcampClient,
    tags: &[&str],
    size: u32,
) -> Result<Vec<RelatedTag>> {
    let payload = serde_json::json!({
        "tags": tags,
        "size": size,
    });

    let resp = client.post_json(RELATED_TAGS_URL, &payload).await?;
    let json: serde_json::Value =
        serde_json::from_str(&resp).context("Failed to parse related tags response")?;

    let mut related = Vec::new();

    if let Some(singles) = json["single"].as_array() {
        for group in singles {
            if let Some(tags) = group["related"].as_array() {
                for tag in tags {
                    if let (Some(name), Some(value)) =
                        (tag["name"].as_str(), tag["value"].as_str())
                    {
                        related.push(RelatedTag {
                            name: name.to_string(),
                            value: value.to_string(),
                        });
                    }
                }
            }
        }
    }

    Ok(related)
}
