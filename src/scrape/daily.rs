use std::sync::LazyLock;

use anyhow::Result;
use scraper::{Html, Selector};

use crate::client::BandcampClient;
use crate::types::{Article, ArticleDetail};

const DAILY_URL: &str = "https://daily.bandcamp.com";

// Cached selectors for article list parsing
static ARTICLE_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".list-article, article.spotlight, .article-info-block").unwrap()
});
static TITLE_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".title a, .list-article-title a, h1 a, a.title").unwrap()
});
static CAT_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".article-category, .cat-label, .subtitle").unwrap()
});
static DAILY_IMG_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("img").unwrap());
static BODY_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("article .body, .article-body, .tralbum-about, article p").unwrap()
});

pub async fn list_articles(client: &BandcampClient, page: u32) -> Result<Vec<Article>> {
    let url = if page <= 1 {
        DAILY_URL.to_string()
    } else {
        format!("{}?page={}", DAILY_URL, page)
    };
    let html_str = client.get(&url).await?;
    let document = Html::parse_document(&html_str);

    let mut articles = Vec::new();

    for el in document.select(&ARTICLE_SEL) {
        let title_el = el.select(&TITLE_SEL).next();
        let title = title_el
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let href = title_el
            .and_then(|e| e.value().attr("href"))
            .unwrap_or("");
        let article_url = if href.starts_with("http") {
            href.to_string()
        } else {
            format!("{}{}", DAILY_URL, href)
        };

        let category = el
            .select(&CAT_SEL)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());

        let image_url = el
            .select(&DAILY_IMG_SEL)
            .next()
            .and_then(|e| {
                e.value()
                    .attr("src")
                    .or_else(|| e.value().attr("data-original"))
            })
            .map(|s| s.to_string());

        articles.push(Article {
            title,
            url: article_url,
            category,
            author: None,
            date: None,
            image_url,
        });
    }

    Ok(articles)
}

pub async fn get_article(client: &BandcampClient, url: &str) -> Result<ArticleDetail> {
    let html_str = client.get(url).await?;
    let document = Html::parse_document(&html_str);

    let title = crate::scrape::select_text(&document, "article h1, .article-title, h1.title")
        .unwrap_or_else(|| "Untitled".to_string());

    let author = crate::scrape::select_text(&document, ".article-author, .byline, .author");
    let date = crate::scrape::select_text(&document, ".article-date, time, .date");

    // Get article body text
    let body: String = document
        .select(&BODY_SEL)
        .map(|el| el.text().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n\n")
        .trim()
        .to_string();

    Ok(ArticleDetail {
        title,
        url: url.to_string(),
        author,
        date,
        body,
    })
}
