use anyhow::Result;
use scraper::{Html, Selector};

use crate::client::BandcampClient;
use crate::types::{Article, ArticleDetail};

const DAILY_URL: &str = "https://daily.bandcamp.com";

pub async fn list_articles(client: &BandcampClient, page: u32) -> Result<Vec<Article>> {
    let url = if page <= 1 {
        DAILY_URL.to_string()
    } else {
        format!("{}?page={}", DAILY_URL, page)
    };
    let html_str = client.get(&url).await?;
    let document = Html::parse_document(&html_str);

    let mut articles = Vec::new();

    // Try multiple selectors for article list items
    let article_sel =
        Selector::parse(".list-article, article.spotlight, .article-info-block").unwrap();
    let title_sel = Selector::parse(".title a, .list-article-title a, h1 a, a.title").unwrap();
    let cat_sel = Selector::parse(".article-category, .cat-label, .subtitle").unwrap();
    let img_sel = Selector::parse("img").unwrap();

    for el in document.select(&article_sel) {
        let title_el = el.select(&title_sel).next();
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
            .select(&cat_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());

        let image_url = el
            .select(&img_sel)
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
    let body_sel = Selector::parse("article .body, .article-body, .tralbum-about, article p")
        .unwrap_or_else(|_| Selector::parse("article").unwrap());

    let body: String = document
        .select(&body_sel)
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
