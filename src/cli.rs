use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::client::BandcampClient;
use crate::config;
use crate::player::Player;
use crate::scrape;
use crate::types::DiscoverParams;

#[derive(Parser)]
#[command(name = "bc", about = "Browse, discover, and stream Bandcamp from the terminal", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Search Bandcamp
    Search {
        query: String,
        #[arg(short, long, default_value = "all")]
        r#type: String,
        #[arg(short, long, default_value_t = 1)]
        page: u32,
    },
    /// Stream a Bandcamp album or track
    Play {
        url: String,
        #[arg(short, long)]
        track: Option<u32>,
    },
    /// View album details
    Album { url: String },
    /// View artist/label info
    Artist { url: String },
    /// Browse Bandcamp Discover
    Discover {
        #[arg(short, long)]
        genre: Option<String>,
        #[arg(short, long, default_value = "top")]
        sort: String,
        #[arg(long)]
        options: bool,
    },
    /// Browse Bandcamp Daily
    Daily {
        #[arg(short, long)]
        read: Option<String>,
        #[arg(short, long, default_value_t = 1)]
        page: u32,
    },
    /// Find related tags
    Tag {
        tag: String,
        #[arg(short, long, default_value_t = 10)]
        size: u32,
    },
    /// Manage authentication
    Auth {
        #[arg(long)]
        set: Option<String>,
        #[arg(long)]
        clear: bool,
    },
    /// Download a free/name-your-price album
    Download {
        url: String,
        /// Output directory (default: ~/Music/bc/)
        #[arg(short, long)]
        output: Option<String>,
        /// Format: flac, mp3-320, mp3-v0, aac-hi, vorbis, alac, wav, aiff-lossless
        #[arg(short, long, default_value = "mp3-320")]
        format: String,
    },
    /// Browse your collection
    Collection,
    /// View your wishlist
    Wishlist,
}

pub async fn run_command(cmd: Commands) -> Result<()> {
    let cookie = config::get_cookie();
    let client = BandcampClient::new(cookie.as_deref())?;

    match cmd {
        Commands::Search { query, r#type, page } => {
            let results = scrape::search::search(&client, &query, &r#type, page).await?;
            println!();
            for r in &results.items {
                let type_label = match r.result_type.as_str() {
                    "artist" | "label" => format!("\x1b[36m{}\x1b[0m", r.result_type),
                    "album" => format!("\x1b[32m{}\x1b[0m", r.result_type),
                    "track" => format!("\x1b[33m{}\x1b[0m", r.result_type),
                    _ => r.result_type.clone(),
                };
                let artist = r.artist.as_deref().or(r.location.as_deref()).unwrap_or("");
                println!("  {:8} \x1b[1m{}\x1b[0m", type_label, r.name);
                if !artist.is_empty() {
                    println!("           \x1b[2m{}\x1b[0m", artist);
                }
                println!("           \x1b[2m{}\x1b[0m", r.url);
                println!();
            }
            println!("\x1b[2mPage {} of {}\x1b[0m", page, results.total_pages);
        }

        Commands::Play { url, track } => {
            let mut player = Player::new();

            // Try album first, fall back to track
            if let Ok(album) = scrape::album::get_album_info(&client, &url).await {
                let streamable: Vec<_> = album.tracks.iter().filter(|t| t.stream_url.is_some()).collect();
                if streamable.is_empty() {
                    println!("No streamable tracks.");
                    return Ok(());
                }

                if let Some(n) = track {
                    let idx = (n as usize).saturating_sub(1);
                    if let Some(t) = album.tracks.get(idx) {
                        if let Some(ref stream) = t.stream_url {
                            println!("\x1b[1mPlaying track {}: {}\x1b[0m", n, t.name);
                            if let Err(_) = player.play(stream, Some(&format!("{} - {}", album.name, t.name))) {
                                println!("Stream URL: {}", stream);
                            }
                        }
                    } else {
                        println!("Track {} not found (album has {} tracks)", n, album.tracks.len());
                    }
                } else {
                    let t = &streamable[0];
                    let stream = t.stream_url.as_ref().unwrap();
                    println!("\x1b[1mPlaying: {}\x1b[0m", t.name);
                    println!("\x1b[2mfrom {} by {}\x1b[0m", album.name, album.artist.name);
                    if let Err(_) = player.play(stream, Some(&format!("{} - {}", album.name, t.name))) {
                        println!("Stream URL: {}", stream);
                    }
                }
            } else if let Ok(t) = scrape::track::get_track_info(&client, &url).await {
                if let Some(ref stream) = t.stream_url {
                    println!("\x1b[1mPlaying: {}\x1b[0m", t.name);
                    if let Err(_) = player.play(stream, Some(&t.name)) {
                        println!("Stream URL: {}", stream);
                    }
                } else {
                    println!("No stream available for this track.");
                }
            } else {
                anyhow::bail!("Could not fetch album or track info from that URL.");
            }
        }

        Commands::Album { url } => {
            let album = scrape::album::get_album_info(&client, &url).await?;
            println!();
            println!("\x1b[1m{}\x1b[0m", album.name);
            println!("by \x1b[36m{}\x1b[0m", album.artist.name);
            if let Some(ref d) = album.release_date {
                println!("\x1b[2mReleased: {}\x1b[0m", d);
            }
            if !album.tags.is_empty() {
                println!("\x1b[2mTags: {}\x1b[0m", album.tags.join(", "));
            }
            println!();
            for (i, t) in album.tracks.iter().enumerate() {
                let marker = if t.stream_url.is_some() { "\x1b[32m▶\x1b[0m" } else { "\x1b[2m○\x1b[0m" };
                let dur = t.duration.map(|d| {
                    let m = (d / 60.0) as u32;
                    let s = (d % 60.0) as u32;
                    format!("{}:{:02}", m, s)
                }).unwrap_or_else(|| "-".to_string());
                println!("  {:2}. {} {}  \x1b[2m{}\x1b[0m", i + 1, marker, t.name, dur);
            }
        }

        Commands::Artist { url } => {
            let info = scrape::artist::get_artist_info(&client, &url).await?;
            println!();
            println!("\x1b[1m{}\x1b[0m", info.name);
            if let Some(ref loc) = info.location {
                println!("\x1b[2m{}\x1b[0m", loc);
            }
            if let Some(ref desc) = info.description {
                let truncated = if desc.len() > 200 { &desc[..200] } else { desc };
                println!("\n{}", truncated);
            }
            if !info.discography.is_empty() {
                println!("\n\x1b[1mDiscography:\x1b[0m");
                for item in &info.discography {
                    println!("  \x1b[2m[{}]\x1b[0m {}", item.item_type, item.name);
                    println!("       \x1b[2m{}\x1b[0m", item.url);
                }
            }
        }

        Commands::Discover { genre, sort, options } => {
            if options {
                let opts = scrape::discover::get_discover_options(&client).await?;
                println!("\n\x1b[1mGenres:\x1b[0m");
                for g in &opts.genres {
                    println!("  {} — {}", g.value, g.name);
                }
                println!("\n\x1b[1mSort:\x1b[0m");
                for s in &opts.sort_bys {
                    println!("  {} — {}", s.value, s.name);
                }
                return Ok(());
            }

            let params = DiscoverParams {
                genre,
                sort_by: Some(sort),
                ..Default::default()
            };
            let results = scrape::discover::discover(&client, &params).await?;
            println!("\n\x1b[1mBandcamp Discover:\x1b[0m\n");
            for r in &results.items {
                println!("  \x1b[1m{}\x1b[0m — {}", r.name, r.artist.name);
                if !r.tags.is_empty() {
                    println!("  \x1b[2m{}\x1b[0m", r.tags.join(", "));
                }
                println!("  \x1b[2m{}\x1b[0m\n", r.url);
            }
        }

        Commands::Daily { read, page } => {
            if let Some(ref url) = read {
                let article = scrape::daily::get_article(&client, url).await?;
                println!("\n\x1b[1m{}\x1b[0m", article.title);
                if let Some(ref a) = article.author {
                    println!("\x1b[2mby {}\x1b[0m", a);
                }
                if let Some(ref d) = article.date {
                    println!("\x1b[2m{}\x1b[0m", d);
                }
                println!("\n{}", article.body);
            } else {
                let articles = scrape::daily::list_articles(&client, page).await?;
                println!("\n\x1b[1mBandcamp Daily:\x1b[0m\n");
                for a in &articles {
                    println!("  \x1b[1m{}\x1b[0m", a.title);
                    if let Some(ref cat) = a.category {
                        println!("  \x1b[2m{}\x1b[0m", cat);
                    }
                    println!("  \x1b[2m{}\x1b[0m\n", a.url);
                }
            }
        }

        Commands::Tag { tag, size } => {
            let tags = scrape::tag::get_related_tags(&client, &[tag.as_str()], size).await?;
            println!("\n\x1b[1mTags related to \"{}\":\x1b[0m\n", tag);
            for t in &tags {
                println!("  \x1b[36m{}\x1b[0m", t.name);
            }
        }

        Commands::Auth { set, clear } => {
            if let Some(cookie) = set {
                config::set_cookie(&cookie)?;
                println!("\x1b[32mCookie saved.\x1b[0m");
            } else if clear {
                config::clear_cookie()?;
                println!("Cookie cleared.");
            } else {
                match config::get_cookie() {
                    Some(_) => println!("\x1b[32mAuthenticated (cookie set)\x1b[0m"),
                    None => {
                        println!("Not authenticated.");
                        println!("Use: \x1b[1mbc auth --set <cookie>\x1b[0m");
                    }
                }
            }
        }

        Commands::Download { url, output, format } => {
            let album = scrape::album::get_album_info(&client, &url).await?;

            let dl_url = match &album.free_download_url {
                Some(url) => url.clone(),
                None => {
                    if album.minimum_price.unwrap_or(f64::MAX) > 0.0 {
                        anyhow::bail!(
                            "This album costs ${:.2}. Open in browser to purchase:\n  {}",
                            album.minimum_price.unwrap_or(0.0),
                            album.url
                        );
                    }
                    anyhow::bail!("No free download available for this album.");
                }
            };

            println!("\x1b[1mDownloading:\x1b[0m {} by {}", album.name, album.artist.name);
            println!("\x1b[2mFormat: {}\x1b[0m", format);

            let download_url = scrape::download::get_free_download_url(&client, &dl_url, &format).await?;

            let dir = output
                .map(std::path::PathBuf::from)
                .unwrap_or_else(config::get_download_dir);
            std::fs::create_dir_all(&dir)?;

            let filename = format!("{} - {}.zip", album.artist.name, album.name)
                .replace("/", "-")
                .replace("\\", "-");
            let path = dir.join(&filename);

            println!("\x1b[2mSaving to: {}\x1b[0m", path.display());
            client.download_to_file(&download_url, &path).await?;
            println!("\x1b[32m✓ Downloaded to {}\x1b[0m", path.display());
        }

        Commands::Collection => {
            if config::get_cookie().is_none() {
                println!("\x1b[31mNot authenticated. Run: bc auth --set <cookie>\x1b[0m");
                return Ok(());
            }
            let items = scrape::fan::get_collection(&client).await?;
            println!("\n\x1b[1mYour Collection:\x1b[0m\n");
            for a in &items {
                println!("  \x1b[1m{}\x1b[0m — {}", a.name, a.artist.name);
                println!("  \x1b[2m{}\x1b[0m\n", a.url);
            }
        }

        Commands::Wishlist => {
            if config::get_cookie().is_none() {
                println!("\x1b[31mNot authenticated. Run: bc auth --set <cookie>\x1b[0m");
                return Ok(());
            }
            let items = scrape::fan::get_wishlist(&client).await?;
            println!("\n\x1b[1mYour Wishlist:\x1b[0m\n");
            for a in &items {
                println!("  \x1b[1m{}\x1b[0m — {}", a.name, a.artist.name);
                println!("  \x1b[2m{}\x1b[0m\n", a.url);
            }
        }
    }

    Ok(())
}
