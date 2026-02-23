use anyhow::Result;
use crossterm::event::{self, Event, KeyCode};
use lru::LruCache;
use ratatui::prelude::*;
use ratatui::widgets::ListState;
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use crate::client::BandcampClient;
use crate::config;
use crate::player::Player;
use crate::scrape;
use crate::types::{
    Album, ArtistInfo, Article, DiscoverOptions, DiscoverParams, SearchResult,
};

use super::queue::Queue;

// ── View & Mode Enums ─────────────────────────────────────

#[derive(Clone, PartialEq)]
pub(super) enum View {
    Home,
    AlbumDetail,
    ArtistDetail,
    QueueView,
    Help,
}

#[derive(PartialEq, Clone, Copy)]
pub(super) enum HomeTab {
    Daily,
    Discover,
    Collection,
    Wishlist,
    Search,
}

impl HomeTab {
    pub fn all() -> &'static [HomeTab] {
        &[
            HomeTab::Daily,
            HomeTab::Discover,
            HomeTab::Collection,
            HomeTab::Wishlist,
            HomeTab::Search,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            HomeTab::Daily => "Daily",
            HomeTab::Discover => "Discover",
            HomeTab::Collection => "Collection",
            HomeTab::Wishlist => "Wishlist",
            HomeTab::Search => "Search",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            HomeTab::Daily => "📰",
            HomeTab::Discover => "🔍",
            HomeTab::Collection => "📦",
            HomeTab::Wishlist => "💜",
            HomeTab::Search => "🔎",
        }
    }

    pub fn next(&self) -> HomeTab {
        let tabs = Self::all();
        let idx = tabs.iter().position(|t| t == self).unwrap_or(0);
        tabs[(idx + 1) % tabs.len()]
    }

    pub fn prev(&self) -> HomeTab {
        let tabs = Self::all();
        let idx = tabs.iter().position(|t| t == self).unwrap_or(0);
        tabs[(idx + tabs.len() - 1) % tabs.len()]
    }
}

#[derive(PartialEq)]
pub(super) enum InputMode {
    Normal,
    Search,
    FilterGenre,
    FilterSort,
}

// ── Background Task Results ───────────────────────────────

enum AsyncResult {
    AlbumLoaded(Result<Album>),
    ArtistLoaded(Result<ArtistInfo>),
    SearchDone(String, Result<crate::types::SearchResults>),
    DiscoverDone(Result<crate::types::DiscoverResult>),
    QueueAlbum(Result<Album>),
    PlayAlbum(Result<Album>, String),
    PlayTrack(Result<crate::types::Track>, String),
    DownloadStarted(String),
    DownloadComplete(Result<String>),
}

// ── App State ─────────────────────────────────────────────

pub(super) struct App {
    // View
    pub(super) view_stack: Vec<View>,
    pub(super) input_mode: InputMode,
    pub(super) home_tab: HomeTab,

    // Search
    pub(super) search_input: String,
    pub(super) search_results: Vec<SearchResult>,
    pub(super) search_state: ListState,

    // Daily
    pub(super) daily_articles: Vec<Article>,
    pub(super) daily_state: ListState,

    // Discover
    pub(super) discover_items: Vec<Album>,
    pub(super) discover_state: ListState,
    pub(super) discover_options: Option<DiscoverOptions>,
    pub(super) discover_genre_idx: usize,
    pub(super) discover_sort_idx: usize,
    pub(super) filter_state: ListState,

    // Collection / Wishlist
    pub(super) collection_items: Vec<Album>,
    pub(super) collection_state: ListState,
    pub(super) wishlist_items: Vec<Album>,
    pub(super) wishlist_state: ListState,

    // Album detail
    pub(super) detail_album: Option<Album>,
    pub(super) detail_track_state: ListState,

    // Artist detail
    pub(super) detail_artist: Option<ArtistInfo>,
    pub(super) detail_disco_state: ListState,

    // Queue
    pub(super) queue: Queue,
    pub(super) queue_state: ListState,

    // Player
    pub(super) player: Player,
    pub(super) client: BandcampClient,
    pub(super) status_msg: String,
    pub(super) now_playing_title: Option<String>,
    pub(super) now_playing_album_url: Option<String>,
    pub(super) last_progress_check: Instant,
    pub(super) cached_position: Option<f64>,
    pub(super) cached_duration: Option<f64>,
    pub(super) cached_paused: Option<bool>,

    // Download state
    pub(super) download_progress: Option<String>,
    pub(super) pending_download: Option<(String, String)>,
    pub(super) pending_open_browser: Option<String>,

    // Pending async actions (set by key handlers, consumed by main loop)
    pub(super) pending_play: Option<String>,
    pub(super) pending_album_url: Option<String>,
    pub(super) pending_artist_url: Option<String>,

    // Background task channel
    async_tx: mpsc::UnboundedSender<AsyncResult>,
    async_rx: mpsc::UnboundedReceiver<AsyncResult>,
    pub(super) loading: bool,

    // LRU caches
    pub(super) album_cache: LruCache<String, Album>,
    pub(super) artist_cache: LruCache<String, ArtistInfo>,

    // Search history
    pub(super) search_history: Vec<String>,
    pub(super) search_history_idx: Option<usize>,

    // Help scroll
    pub(super) help_scroll_offset: u16,

    // g-key prefix for gg (with timeout)
    pub(super) g_pressed_at: Option<Instant>,

    pub(super) should_quit: bool,
}

impl App {
    pub(super) fn new() -> Result<Self> {
        let cookie = config::get_cookie();
        let client = BandcampClient::new(cookie.as_deref())?;
        let (async_tx, async_rx) = mpsc::unbounded_channel();
        Ok(Self {
            view_stack: vec![View::Home],
            input_mode: InputMode::Normal,
            home_tab: HomeTab::Daily,

            search_input: String::new(),
            search_results: Vec::new(),
            search_state: ListState::default(),

            daily_articles: Vec::new(),
            daily_state: ListState::default(),

            discover_items: Vec::new(),
            discover_state: ListState::default(),
            discover_options: None,
            discover_genre_idx: 0,
            discover_sort_idx: 0,
            filter_state: ListState::default(),

            collection_items: Vec::new(),
            collection_state: ListState::default(),
            wishlist_items: Vec::new(),
            wishlist_state: ListState::default(),

            detail_album: None,
            detail_track_state: ListState::default(),
            detail_artist: None,
            detail_disco_state: ListState::default(),

            queue: Queue::new(),
            queue_state: ListState::default(),

            player: Player::new(),
            client,
            status_msg: "Loading…".to_string(),
            now_playing_title: None,
            now_playing_album_url: None,
            last_progress_check: Instant::now(),
            cached_position: None,
            cached_duration: None,
            cached_paused: None,

            download_progress: None,
            pending_download: None,
            pending_open_browser: None,

            pending_play: None,
            pending_album_url: None,
            pending_artist_url: None,

            async_tx,
            async_rx,
            loading: false,

            album_cache: LruCache::new(NonZeroUsize::new(20).unwrap()),
            artist_cache: LruCache::new(NonZeroUsize::new(20).unwrap()),

            search_history: Vec::new(),
            search_history_idx: None,

            help_scroll_offset: 0,

            g_pressed_at: None,

            should_quit: false,
        })
    }

    pub(super) fn current_view(&self) -> &View {
        self.view_stack.last().unwrap_or(&View::Home)
    }

    pub(super) fn push_view(&mut self, view: View) {
        self.view_stack.push(view);
    }

    pub(super) fn pop_view(&mut self) {
        if self.view_stack.len() > 1 {
            self.view_stack.pop();
        }
    }

    // ── Background Task Spawning ──────────────────────────

    fn spawn_album_load(&self, url: String) {
        let client = self.client.clone();
        let tx = self.async_tx.clone();
        tokio::spawn(async move {
            let result = scrape::album::get_album_info(&client, &url).await;
            let _ = tx.send(AsyncResult::AlbumLoaded(result));
        });
    }

    fn spawn_artist_load(&self, url: String) {
        let client = self.client.clone();
        let tx = self.async_tx.clone();
        tokio::spawn(async move {
            let result = scrape::artist::get_artist_info(&client, &url).await;
            let _ = tx.send(AsyncResult::ArtistLoaded(result));
        });
    }

    fn spawn_search(&self, query: String) {
        let client = self.client.clone();
        let tx = self.async_tx.clone();
        let q = query.clone();
        tokio::spawn(async move {
            let result = scrape::search::search(&client, &q, "all", 1).await;
            let _ = tx.send(AsyncResult::SearchDone(query, result));
        });
    }

    fn spawn_discover_refresh(&self) {
        let genre = if self.discover_genre_idx == 0 {
            None
        } else {
            self.discover_options.as_ref().and_then(|opts| {
                opts.genres
                    .get(self.discover_genre_idx - 1)
                    .map(|g| g.value.clone())
            })
        };
        let sort = self
            .discover_options
            .as_ref()
            .and_then(|opts| {
                opts.sort_bys
                    .get(self.discover_sort_idx)
                    .map(|s| s.value.clone())
            })
            .unwrap_or_else(|| "top".to_string());

        let params = DiscoverParams {
            genre,
            sort_by: Some(sort),
            ..Default::default()
        };

        let client = self.client.clone();
        let tx = self.async_tx.clone();
        tokio::spawn(async move {
            let result = scrape::discover::discover(&client, &params).await;
            let _ = tx.send(AsyncResult::DiscoverDone(result));
        });
    }

    fn spawn_queue_album(&self, url: String) {
        let client = self.client.clone();
        let tx = self.async_tx.clone();
        tokio::spawn(async move {
            let result = scrape::album::get_album_info(&client, &url).await;
            let _ = tx.send(AsyncResult::QueueAlbum(result));
        });
    }

    pub(super) fn spawn_play_url(&self, url: String) {
        let client = self.client.clone();
        let tx = self.async_tx.clone();
        let u = url.clone();
        tokio::spawn(async move {
            // Try album first
            let album_result = scrape::album::get_album_info(&client, &u).await;
            if album_result.is_ok() {
                let _ = tx.send(AsyncResult::PlayAlbum(album_result, u));
                return;
            }
            // Fall back to track
            let track_result = scrape::track::get_track_info(&client, &u).await;
            let _ = tx.send(AsyncResult::PlayTrack(track_result, u));
        });
    }

    fn spawn_download(&self, free_download_url: String, album_name: String) {
        let client = self.client.clone();
        let tx = self.async_tx.clone();
        let download_dir = crate::config::get_download_dir();
        tokio::spawn(async move {
            let _ = tx.send(AsyncResult::DownloadStarted(format!(
                "Downloading {}...",
                album_name
            )));
            match crate::scrape::download::get_free_download_url(
                &client,
                &free_download_url,
                "mp3-320",
            )
            .await
            {
                Ok(url) => {
                    std::fs::create_dir_all(&download_dir).ok();
                    let filename = format!("{}.zip", album_name.replace('/', "-"));
                    let path = download_dir.join(&filename);
                    match client.download_to_file(&url, &path).await {
                        Ok(_) => {
                            let _ = tx.send(AsyncResult::DownloadComplete(Ok(
                                path.display().to_string()
                            )));
                        }
                        Err(e) => {
                            let _ = tx.send(AsyncResult::DownloadComplete(Err(e)));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(AsyncResult::DownloadComplete(Err(e)));
                }
            }
        });
    }

    // ── Process Background Results ────────────────────────

    fn process_async_results(&mut self) {
        while let Ok(result) = self.async_rx.try_recv() {
            self.loading = false;
            match result {
                AsyncResult::AlbumLoaded(Ok(album)) => {
                    self.album_cache.put(album.url.clone(), album.clone());
                    let track_count = album.tracks.len();
                    self.detail_album = Some(album);
                    self.detail_track_state = ListState::default();
                    if track_count > 0 {
                        self.detail_track_state.select(Some(0));
                    }
                    self.push_view(View::AlbumDetail);
                    self.status_msg = "Enter play · a queue album · Esc back".to_string();
                }
                AsyncResult::AlbumLoaded(Err(e)) => {
                    self.status_msg = format!("Album error: {}", e);
                }
                AsyncResult::ArtistLoaded(Ok(info)) => {
                    self.artist_cache.put(info.url.clone(), info.clone());
                    let disco_count = info.discography.len();
                    self.detail_artist = Some(info);
                    self.detail_disco_state = ListState::default();
                    if disco_count > 0 {
                        self.detail_disco_state.select(Some(0));
                    }
                    self.push_view(View::ArtistDetail);
                    self.status_msg = "Enter open album · Esc back".to_string();
                }
                AsyncResult::ArtistLoaded(Err(e)) => {
                    self.status_msg = format!("Artist error: {}", e);
                }
                AsyncResult::SearchDone(query, Ok(results)) => {
                    let count = results.items.len();
                    self.search_results = results.items;
                    self.home_tab = HomeTab::Search;
                    self.search_state = ListState::default();
                    if !self.search_results.is_empty() {
                        self.search_state.select(Some(0));
                    }
                    self.status_msg = format!("{} results for \"{}\"", count, query);
                }
                AsyncResult::SearchDone(_, Err(e)) => {
                    self.status_msg = format!("Search error: {}", e);
                }
                AsyncResult::DiscoverDone(Ok(result)) => {
                    self.discover_items = result.items;
                    self.discover_state.select(if self.discover_items.is_empty() {
                        None
                    } else {
                        Some(0)
                    });
                    let genre_label = self.current_genre_label();
                    let sort_label = self.current_sort_label();
                    self.status_msg = format!("Discover: {} / {}", genre_label, sort_label);
                }
                AsyncResult::DiscoverDone(Err(e)) => {
                    self.status_msg = format!("Discover error: {}", e);
                }
                AsyncResult::QueueAlbum(Ok(album)) => {
                    self.enqueue_album(album);
                }
                AsyncResult::QueueAlbum(Err(_)) => {
                    self.status_msg = "Could not queue that URL".to_string();
                }
                AsyncResult::PlayAlbum(Ok(album), _url) => {
                    let streamable: Vec<_> = album
                        .tracks
                        .iter()
                        .filter(|t| t.stream_url.is_some())
                        .collect();
                    if streamable.is_empty() {
                        self.status_msg = "No streamable tracks".to_string();
                        return;
                    }
                    let track = &streamable[0];
                    let title = format!("{} — {}", track.name, album.artist.name);
                    match self
                        .player
                        .play(track.stream_url.as_ref().unwrap(), Some(&title))
                    {
                        Ok(_) => {
                            self.status_msg = format!("▶ {}", title);
                            self.now_playing_title = Some(title);
                        }
                        Err(e) => self.status_msg = format!("Play error: {}", e),
                    }
                }
                AsyncResult::PlayAlbum(Err(_), _) | AsyncResult::PlayTrack(Err(_), _) => {
                    self.status_msg = "Could not play that URL".to_string();
                }
                AsyncResult::DownloadStarted(msg) => {
                    self.download_progress = Some(msg);
                }
                AsyncResult::DownloadComplete(Ok(path)) => {
                    self.download_progress = None;
                    self.status_msg = format!("✓ Downloaded to {}", path);
                }
                AsyncResult::DownloadComplete(Err(e)) => {
                    self.download_progress = None;
                    self.status_msg = format!("Download failed: {}", e);
                }
                AsyncResult::PlayTrack(Ok(track), _url) => {
                    if let Some(ref stream) = track.stream_url {
                        let artist = track
                            .artist
                            .as_ref()
                            .map(|a| a.name.as_str())
                            .unwrap_or("Unknown");
                        let title = format!("{} — {}", track.name, artist);
                        match self.player.play(stream, Some(&title)) {
                            Ok(_) => {
                                self.status_msg = format!("▶ {}", title);
                                self.now_playing_title = Some(title);
                            }
                            Err(e) => self.status_msg = format!("Play error: {}", e),
                        }
                    } else {
                        self.status_msg = "No stream available".to_string();
                    }
                }
            }
        }
    }

    // ── Data Loading (initial, still blocking since we need it before first draw) ──

    async fn load_initial_data(&mut self) {
        let default_params = DiscoverParams::default();
        let has_cookie = config::get_cookie().is_some();
        let client = &self.client;

        let (daily, discover, options, collection, wishlist) = tokio::join!(
            scrape::daily::list_articles(client, 1),
            scrape::discover::discover(client, &default_params),
            scrape::discover::get_discover_options(client),
            async {
                if has_cookie {
                    scrape::fan::get_collection(client).await
                } else {
                    Ok(vec![])
                }
            },
            async {
                if has_cookie {
                    scrape::fan::get_wishlist(client).await
                } else {
                    Ok(vec![])
                }
            },
        );

        match daily {
            Ok(articles) => self.daily_articles = articles,
            Err(e) => self.status_msg = format!("Daily: {}", e),
        }
        match discover {
            Ok(result) => self.discover_items = result.items,
            Err(e) => self.status_msg = format!("Discover: {}", e),
        }
        if let Ok(opts) = options {
            self.discover_options = Some(opts);
        }
        if let Ok(items) = collection {
            self.collection_items = items;
        }
        if let Ok(items) = wishlist {
            self.wishlist_items = items;
        }

        if !self.daily_articles.is_empty() {
            self.daily_state.select(Some(0));
        }
        if !self.discover_items.is_empty() {
            self.discover_state.select(Some(0));
        }
        if !self.collection_items.is_empty() {
            self.collection_state.select(Some(0));
        }
        if !self.wishlist_items.is_empty() {
            self.wishlist_state.select(Some(0));
        }

        self.status_msg =
            "Ready — ? help · Tab/1-5 panels · / search · Enter open · p pause".to_string();
    }

    pub(super) fn current_genre_label(&self) -> String {
        if self.discover_genre_idx == 0 {
            "All Genres".to_string()
        } else {
            self.discover_options
                .as_ref()
                .and_then(|opts| {
                    opts.genres
                        .get(self.discover_genre_idx - 1)
                        .map(|g| g.name.clone())
                })
                .unwrap_or_else(|| "All Genres".to_string())
        }
    }

    pub(super) fn current_sort_label(&self) -> String {
        self.discover_options
            .as_ref()
            .and_then(|opts| {
                opts.sort_bys
                    .get(self.discover_sort_idx)
                    .map(|s| s.name.clone())
            })
            .unwrap_or_else(|| "Top".to_string())
    }
}

// ── Terminal Setup / Main Loop ────────────────────────────

fn restore_terminal() {
    let _ = crossterm::terminal::disable_raw_mode();
    let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);
}

pub async fn run() -> Result<()> {
    use std::io::IsTerminal;
    if !std::io::stdout().is_terminal() {
        anyhow::bail!("TUI requires an interactive terminal. Use a subcommand instead (bc --help).");
    }

    crossterm::terminal::enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;

    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        original_hook(info);
    }));

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal).await;
    restore_terminal();
    result
}

async fn run_app(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>) -> Result<()> {
    let mut app = App::new()?;
    app.load_initial_data().await;

    loop {
        // Poll background task results (non-blocking)
        app.process_async_results();

        // Update playback progress
        app.update_playback_cache();

        // Draw
        terminal.draw(|f| app.render(f))?;

        // Dispatch pending actions as background tasks
        if let Some(url) = app.pending_album_url.take() {
            if let Some(cached) = app.album_cache.get(&url).cloned() {
                let track_count = cached.tracks.len();
                app.detail_album = Some(cached);
                app.detail_track_state = ListState::default();
                if track_count > 0 {
                    app.detail_track_state.select(Some(0));
                }
                app.push_view(View::AlbumDetail);
                app.status_msg = "Enter play · a queue album · Esc back".to_string();
            } else {
                app.loading = true;
                app.status_msg = "Loading album…".to_string();
                app.spawn_album_load(url);
            }
        }

        if let Some(url) = app.pending_artist_url.take() {
            if let Some(cached) = app.artist_cache.get(&url).cloned() {
                let disco_count = cached.discography.len();
                app.detail_artist = Some(cached);
                app.detail_disco_state = ListState::default();
                if disco_count > 0 {
                    app.detail_disco_state.select(Some(0));
                }
                app.push_view(View::ArtistDetail);
                app.status_msg = "Enter open album · Esc back".to_string();
            } else {
                app.loading = true;
                app.status_msg = "Loading artist…".to_string();
                app.spawn_artist_load(url);
            }
        }

        if let Some(url) = app.pending_play.take() {
            if let Some(album_url) = url.strip_prefix("queue:") {
                app.loading = true;
                app.status_msg = "Queueing…".to_string();
                app.spawn_queue_album(album_url.to_string());
            } else {
                app.loading = true;
                app.status_msg = format!("Loading: {}…", url);
                app.spawn_play_url(url);
            }
        }

        if let Some((url, name)) = app.pending_download.take() {
            app.spawn_download(url, name);
        }

        if let Some(url) = app.pending_open_browser.take() {
            if let Err(e) = open::that(&url) {
                app.status_msg = format!("Could not open browser: {}", e);
            } else {
                app.status_msg =
                    "Opened in browser — purchase there, then refresh Collection".to_string();
            }
        }

        // Poll terminal events (100ms timeout so we stay responsive)
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                let was_search = app.input_mode == InputMode::Search;
                let was_filter_genre = app.input_mode == InputMode::FilterGenre;
                let was_filter_sort = app.input_mode == InputMode::FilterSort;
                let search_text = app.search_input.clone();
                let old_genre_idx = app.discover_genre_idx;
                let old_sort_idx = app.discover_sort_idx;

                app.handle_key(key);

                // Search triggered
                if was_search
                    && app.input_mode == InputMode::Normal
                    && key.code == KeyCode::Enter
                    && !search_text.is_empty()
                {
                    // Push to search history (deduplicate against last entry, cap at 10)
                    if app.search_history.last() != Some(&search_text) {
                        app.search_history.push(search_text.clone());
                        if app.search_history.len() > 10 {
                            app.search_history.remove(0);
                        }
                    }
                    app.loading = true;
                    app.status_msg = format!("Searching: {}…", search_text);
                    app.spawn_search(search_text);
                }

                // Genre/sort filter changed
                if (was_filter_genre || was_filter_sort)
                    && app.input_mode == InputMode::Normal
                    && key.code == KeyCode::Enter
                {
                    if app.discover_genre_idx != old_genre_idx
                        || app.discover_sort_idx != old_sort_idx
                    {
                        app.loading = true;
                        app.status_msg = "Loading discover…".to_string();
                        app.spawn_discover_refresh();
                    }
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}
