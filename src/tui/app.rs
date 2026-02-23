use anyhow::Result;
use crossterm::event::{self, Event, KeyCode};
use ratatui::prelude::*;
use ratatui::widgets::ListState;
use std::time::{Duration, Instant};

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
}

impl HomeTab {
    pub fn all() -> &'static [HomeTab] {
        &[
            HomeTab::Daily,
            HomeTab::Discover,
            HomeTab::Collection,
            HomeTab::Wishlist,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            HomeTab::Daily => "Daily",
            HomeTab::Discover => "Discover",
            HomeTab::Collection => "Collection",
            HomeTab::Wishlist => "Wishlist",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            HomeTab::Daily => "📰",
            HomeTab::Discover => "🔍",
            HomeTab::Collection => "📦",
            HomeTab::Wishlist => "💜",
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

// ── App State ─────────────────────────────────────────────

pub(super) struct App {
    // View
    pub(super) view_stack: Vec<View>,
    pub(super) input_mode: InputMode,
    pub(super) home_tab: HomeTab,

    // Search
    pub(super) search_input: String,
    pub(super) search_results: Vec<SearchResult>,
    pub(super) showing_search: bool,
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
    pub(super) last_progress_check: Instant,
    pub(super) cached_position: Option<f64>,
    pub(super) cached_duration: Option<f64>,
    pub(super) cached_paused: Option<bool>,

    // Pending async actions
    pub(super) pending_play: Option<String>,
    pub(super) pending_album_url: Option<String>,
    pub(super) pending_artist_url: Option<String>,

    // g-key prefix for gg
    pub(super) g_pressed: bool,

    pub(super) should_quit: bool,
}

impl App {
    pub(super) fn new() -> Result<Self> {
        let cookie = config::get_cookie();
        let client = BandcampClient::new(cookie.as_deref())?;
        Ok(Self {
            view_stack: vec![View::Home],
            input_mode: InputMode::Normal,
            home_tab: HomeTab::Daily,

            search_input: String::new(),
            search_results: Vec::new(),
            showing_search: false,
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
            last_progress_check: Instant::now(),
            cached_position: None,
            cached_duration: None,
            cached_paused: None,

            pending_play: None,
            pending_album_url: None,
            pending_artist_url: None,

            g_pressed: false,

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

    // ── Data Loading ──────────────────────────────────────

    async fn load_initial_data(&mut self) {
        let default_params = DiscoverParams::default();
        let (daily, discover) = tokio::join!(
            scrape::daily::list_articles(&self.client, 1),
            scrape::discover::discover(&self.client, &default_params),
        );

        match daily {
            Ok(articles) => self.daily_articles = articles,
            Err(e) => self.status_msg = format!("Daily: {}", e),
        }
        match discover {
            Ok(result) => self.discover_items = result.items,
            Err(e) => self.status_msg = format!("Discover: {}", e),
        }

        if !self.daily_articles.is_empty() {
            self.daily_state.select(Some(0));
        }
        if !self.discover_items.is_empty() {
            self.discover_state.select(Some(0));
        }

        if let Ok(opts) = scrape::discover::get_discover_options(&self.client).await {
            self.discover_options = Some(opts);
        }

        if config::get_cookie().is_some() {
            if let Ok(items) = scrape::fan::get_collection(&self.client).await {
                self.collection_items = items;
                if !self.collection_items.is_empty() {
                    self.collection_state.select(Some(0));
                }
            }
            if let Ok(items) = scrape::fan::get_wishlist(&self.client).await {
                self.wishlist_items = items;
                if !self.wishlist_items.is_empty() {
                    self.wishlist_state.select(Some(0));
                }
            }
        }

        self.status_msg =
            "Ready — ? help · Tab panels · / search · Enter open · p pause".to_string();
    }

    pub(super) async fn refresh_discover(&mut self) {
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

        self.status_msg = "Loading discover…".to_string();
        match scrape::discover::discover(&self.client, &params).await {
            Ok(result) => {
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
            Err(e) => {
                self.status_msg = format!("Discover error: {}", e);
            }
        }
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

    let mut pending_search: Option<String> = None;
    let mut pending_discover_refresh = false;

    loop {
        app.update_playback_cache();

        terminal.draw(|f| app.render(f))?;

        // Handle pending album load
        if let Some(url) = app.pending_album_url.take() {
            app.load_album_detail(&url).await;
        }

        // Handle pending artist load
        if let Some(url) = app.pending_artist_url.take() {
            app.load_artist_detail(&url).await;
        }

        // Handle pending play
        if let Some(url) = app.pending_play.take() {
            if let Some(album_url) = url.strip_prefix("queue:") {
                let album_url = album_url.to_string();
                app.status_msg = "Queueing…".to_string();
                terminal.draw(|f| app.render(f))?;
                if let Ok(album) =
                    scrape::album::get_album_info(&app.client, &album_url).await
                {
                    app.enqueue_album(album);
                } else {
                    app.status_msg = "Could not queue that URL".to_string();
                }
            } else {
                terminal.draw(|f| app.render(f))?;
                app.play_url(&url).await;
            }
        }

        // Handle pending search
        if let Some(ref query) = pending_search.take() {
            app.status_msg = format!("Searching: {}…", query);
            terminal.draw(|f| app.render(f))?;

            match scrape::search::search(&app.client, query, "all", 1).await {
                Ok(results) => {
                    app.search_results = results.items;
                    app.showing_search = true;
                    app.home_tab = HomeTab::Discover;
                    app.search_state = ListState::default();
                    if !app.search_results.is_empty() {
                        app.search_state.select(Some(0));
                    }
                    app.status_msg =
                        format!("{} results for \"{}\"", app.search_results.len(), query);
                }
                Err(e) => {
                    app.status_msg = format!("Search error: {}", e);
                }
            }
        }

        // Handle pending discover refresh
        if pending_discover_refresh {
            pending_discover_refresh = false;
            app.refresh_discover().await;
        }

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                let was_search = app.input_mode == InputMode::Search;
                let was_filter_genre = app.input_mode == InputMode::FilterGenre;
                let was_filter_sort = app.input_mode == InputMode::FilterSort;
                let search_text = app.search_input.clone();
                let old_genre_idx = app.discover_genre_idx;
                let old_sort_idx = app.discover_sort_idx;

                app.handle_key(key);

                if was_search
                    && app.input_mode == InputMode::Normal
                    && key.code == KeyCode::Enter
                    && !search_text.is_empty()
                {
                    pending_search = Some(search_text);
                }

                if (was_filter_genre || was_filter_sort)
                    && app.input_mode == InputMode::Normal
                    && key.code == KeyCode::Enter
                {
                    if app.discover_genre_idx != old_genre_idx
                        || app.discover_sort_idx != old_sort_idx
                    {
                        pending_discover_refresh = true;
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
