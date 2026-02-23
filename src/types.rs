use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: Option<u64>,
    pub name: String,
    pub url: String,
    pub artist: ArtistRef,
    pub tracks: Vec<Track>,
    pub release_date: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub image_url: Option<String>,
    pub label: Option<LabelRef>,
    pub publisher: Option<UserRef>,
    pub price: Option<f64>,
    pub minimum_price: Option<f64>,
    pub is_purchasable: bool,
    pub is_free: bool,
    pub free_download_url: Option<String>,
    pub is_purchased: Option<bool>,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: Option<u64>,
    pub name: String,
    pub url: Option<String>,
    pub duration: Option<f64>,
    pub stream_url: Option<String>,
    pub stream_url_hq: Option<String>,
    pub artist: Option<ArtistRef>,
    pub position: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistRef {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelRef {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRef {
    pub name: String,
    pub url: Option<String>,
    pub description: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub result_type: String,
    pub name: String,
    pub url: String,
    pub image_url: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub location: Option<String>,
    pub tags: Option<String>,
    pub genre: Option<String>,
    pub release_date: Option<String>,
    pub num_tracks: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResults {
    pub items: Vec<SearchResult>,
    pub total_pages: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverResult {
    pub items: Vec<Album>,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoverParams {
    pub genre: Option<String>,
    pub sort_by: Option<String>,
    pub category: Option<u32>,
    pub location: Option<u32>,
    pub size: Option<u32>,
    pub custom_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverOptions {
    pub genres: Vec<NameValue<String>>,
    pub categories: Vec<NameValue<u32>>,
    pub sort_bys: Vec<NameValue<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NameValue<T> {
    pub name: String,
    pub value: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Article {
    pub title: String,
    pub url: String,
    pub category: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleDetail {
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    pub date: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistInfo {
    pub name: String,
    pub url: String,
    pub location: Option<String>,
    pub description: Option<String>,
    pub image_url: Option<String>,
    pub discography: Vec<DiscographyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscographyItem {
    pub name: String,
    pub url: String,
    pub item_type: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelatedTag {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanInfo {
    pub name: String,
    pub url: String,
    pub image_url: Option<String>,
}
