use anyhow::Result;
use reqwest::{cookie::Jar, Client, Response, Url};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct BandcampClient {
    http: Client,
    #[allow(dead_code)]
    cookie_jar: Arc<Jar>,
}

impl BandcampClient {
    pub fn new(cookie: Option<&str>) -> Result<Self> {
        let jar = Arc::new(Jar::default());
        if let Some(c) = cookie {
            let url = "https://bandcamp.com".parse::<Url>()?;
            jar.add_cookie_str(c, &url);
        }
        let http = Client::builder()
            .cookie_provider(jar.clone())
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            http,
            cookie_jar: jar,
        })
    }

    pub async fn get(&self, url: &str) -> Result<String> {
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.text().await?)
    }

    /// Send a GET request and return the raw response (for streaming downloads).
    pub async fn get_response(&self, url: &str) -> Result<Response> {
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp)
    }

    /// Download a URL directly to a file on disk.
    pub async fn download_to_file(&self, url: &str, path: &std::path::Path) -> Result<()> {
        use tokio::io::AsyncWriteExt;
        let mut resp = self.http.get(url).send().await?.error_for_status()?;
        let mut file = tokio::fs::File::create(path).await?;
        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk).await?;
        }
        Ok(())
    }

    pub async fn post_json<T: serde::Serialize>(&self, url: &str, body: &T) -> Result<String> {
        let resp = self
            .http
            .post(url)
            .json(body)
            .send()
            .await?
            .error_for_status()?;
        Ok(resp.text().await?)
    }
}
