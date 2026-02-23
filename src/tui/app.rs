use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::prelude::*;
use ratatui::widgets::{
    Block, Borders, Clear, List, ListItem, ListState, Paragraph, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Wrap, Gauge,
};
use std::time::{Duration, Instant};

use crate::client::BandcampClient;
use crate::config;
use crate::player::Player;
use crate::scrape;
use crate::types::{
    Album, ArtistInfo, Article, DiscoverOptions, DiscoverParams, SearchResult,
};

use super::queue::{Queue, QueueItem};
use super::theme;

// ── View Stack ────────────────────────────────────────────

#[derive(Clone, PartialEq)]
enum View {
    Home,
    AlbumDetail,
    ArtistDetail,
    QueueView,
    Help,
}

#[derive(PartialEq, Clone, Copy)]
enum HomeTab {
    Daily,
    Discover,
    Collection,
    Wishlist,
}

impl HomeTab {
    fn all() -> &'static [HomeTab] {
        &[
            HomeTab::Daily,
            HomeTab::Discover,
            HomeTab::Collection,
            HomeTab::Wishlist,
        ]
    }

    fn label(&self) -> &'static str {
        match self {
            HomeTab::Daily => "Daily",
            HomeTab::Discover => "Discover",
            HomeTab::Collection => "Collection",
            HomeTab::Wishlist => "Wishlist",
        }
    }

    fn icon(&self) -> &'static str {
        match self {
            HomeTab::Daily => "📰",
            HomeTab::Discover => "🔍",
            HomeTab::Collection => "📦",
            HomeTab::Wishlist => "💜",
        }
    }

    fn next(&self) -> HomeTab {
        let tabs = Self::all();
        let idx = tabs.iter().position(|t| t == self).unwrap_or(0);
        tabs[(idx + 1) % tabs.len()]
    }

    fn prev(&self) -> HomeTab {
        let tabs = Self::all();
        let idx = tabs.iter().position(|t| t == self).unwrap_or(0);
        tabs[(idx + tabs.len() - 1) % tabs.len()]
    }
}

#[derive(PartialEq)]
enum InputMode {
    Normal,
    Search,
    FilterGenre,
    FilterSort,
}

// ── App State ─────────────────────────────────────────────

struct App {
    // View
    view_stack: Vec<View>,
    input_mode: InputMode,
    home_tab: HomeTab,

    // Search
    search_input: String,
    search_results: Vec<SearchResult>,
    showing_search: bool,
    search_state: ListState,

    // Daily
    daily_articles: Vec<Article>,
    daily_state: ListState,

    // Discover
    discover_items: Vec<Album>,
    discover_state: ListState,
    discover_options: Option<DiscoverOptions>,
    discover_genre_idx: usize, // 0 = "All"
    discover_sort_idx: usize,
    filter_state: ListState,

    // Collection / Wishlist
    collection_items: Vec<Album>,
    collection_state: ListState,
    wishlist_items: Vec<Album>,
    wishlist_state: ListState,

    // Album detail view
    detail_album: Option<Album>,
    detail_track_state: ListState,

    // Artist detail view
    detail_artist: Option<ArtistInfo>,
    detail_disco_state: ListState,

    // Queue
    queue: Queue,
    queue_state: ListState,

    // Player
    player: Player,
    client: BandcampClient,
    status_msg: String,
    now_playing_title: Option<String>,
    last_progress_check: Instant,
    cached_position: Option<f64>,
    cached_duration: Option<f64>,
    cached_paused: Option<bool>,

    // Pending async actions
    pending_play: Option<String>,
    pending_album_url: Option<String>,
    pending_artist_url: Option<String>,

    // g-key prefix for gg
    g_pressed: bool,

    should_quit: bool,
}

impl App {
    fn new() -> Result<Self> {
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

    fn current_view(&self) -> &View {
        self.view_stack.last().unwrap_or(&View::Home)
    }

    fn push_view(&mut self, view: View) {
        self.view_stack.push(view);
    }

    fn pop_view(&mut self) {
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

        // Load discover options in background for genre/sort filtering
        if let Ok(opts) = scrape::discover::get_discover_options(&self.client).await {
            self.discover_options = Some(opts);
        }

        // Load collection/wishlist if authenticated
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

    async fn refresh_discover(&mut self) {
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

    fn current_genre_label(&self) -> String {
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

    fn current_sort_label(&self) -> String {
        self.discover_options
            .as_ref()
            .and_then(|opts| {
                opts.sort_bys
                    .get(self.discover_sort_idx)
                    .map(|s| s.name.clone())
            })
            .unwrap_or_else(|| "Top".to_string())
    }

    // ── Key Handling ──────────────────────────────────────

    fn handle_key(&mut self, key: KeyEvent) {
        // Ctrl+C always quits
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match self.input_mode {
            InputMode::Search => self.handle_search_key(key),
            InputMode::FilterGenre => self.handle_filter_genre_key(key),
            InputMode::FilterSort => self.handle_filter_sort_key(key),
            InputMode::Normal => match self.current_view().clone() {
                View::Help => self.handle_help_key(key),
                View::AlbumDetail => self.handle_album_detail_key(key),
                View::ArtistDetail => self.handle_artist_detail_key(key),
                View::QueueView => self.handle_queue_key(key),
                View::Home => self.handle_home_key(key),
            },
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.search_input.clear();
            }
            KeyCode::Enter => {
                self.input_mode = InputMode::Normal;
                // Search will be triggered in main loop
            }
            KeyCode::Backspace => {
                self.search_input.pop();
            }
            KeyCode::Char(c) => {
                self.search_input.push(c);
            }
            _ => {}
        }
    }

    fn handle_filter_genre_key(&mut self, key: KeyEvent) {
        let total = self
            .discover_options
            .as_ref()
            .map(|o| o.genres.len() + 1)
            .unwrap_or(1);

        match key.code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                move_list_cursor(&mut self.filter_state, total, 1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                move_list_cursor(&mut self.filter_state, total, -1);
            }
            KeyCode::Enter => {
                if let Some(idx) = self.filter_state.selected() {
                    self.discover_genre_idx = idx;
                }
                self.input_mode = InputMode::Normal;
                // Refresh will happen in main loop
            }
            _ => {}
        }
    }

    fn handle_filter_sort_key(&mut self, key: KeyEvent) {
        let total = self
            .discover_options
            .as_ref()
            .map(|o| o.sort_bys.len())
            .unwrap_or(1);

        match key.code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                move_list_cursor(&mut self.filter_state, total, 1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                move_list_cursor(&mut self.filter_state, total, -1);
            }
            KeyCode::Enter => {
                if let Some(idx) = self.filter_state.selected() {
                    self.discover_sort_idx = idx;
                }
                self.input_mode = InputMode::Normal;
            }
            _ => {}
        }
    }

    fn handle_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {
                self.pop_view();
            }
            _ => {}
        }
    }

    fn handle_album_detail_key(&mut self, key: KeyEvent) {
        let track_count = self
            .detail_album
            .as_ref()
            .map(|a| a.tracks.len())
            .unwrap_or(0);

        match key.code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => {
                self.pop_view();
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.push_view(View::Help),
            KeyCode::Char('j') | KeyCode::Down => {
                move_list_cursor(&mut self.detail_track_state, track_count, 1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                move_list_cursor(&mut self.detail_track_state, track_count, -1);
            }
            KeyCode::Char('G') => jump_to_end(&mut self.detail_track_state, track_count),
            KeyCode::Char('g') => {
                if self.g_pressed {
                    jump_to_start(&mut self.detail_track_state, track_count);
                    self.g_pressed = false;
                } else {
                    self.g_pressed = true;
                }
            }
            KeyCode::Enter => {
                // Play selected track
                if let Some(album) = &self.detail_album {
                    if let Some(idx) = self.detail_track_state.selected() {
                        if let Some(track) = album.tracks.get(idx) {
                            if let Some(ref url) = track.stream_url {
                                let artist = &album.artist.name;
                                let title =
                                    format!("{} — {}", track.name, artist);
                                if self.player.play(url, Some(&title)).is_ok() {
                                    self.now_playing_title = Some(title.clone());
                                    self.status_msg = format!("▶ {}", title);
                                }
                            }
                        }
                    }
                }
            }
            KeyCode::Char('a') => {
                // Add album to queue
                if let Some(album) = self.detail_album.clone() {
                    let msg = format!("Queued {} tracks from {}", album.tracks.len(), album.name);
                    self.enqueue_album(album);
                    self.status_msg = msg;
                }
            }
            KeyCode::Char('n') => self.play_next_in_queue(),
            KeyCode::Char('N') => self.play_prev_in_queue(),
            KeyCode::Char('p') => self.toggle_pause(),
            _ => {
                if key.code != KeyCode::Char('g') {
                    self.g_pressed = false;
                }
            }
        }
        // Reset g if a non-g key was pressed
        if key.code != KeyCode::Char('g') {
            self.g_pressed = false;
        }
    }

    fn handle_artist_detail_key(&mut self, key: KeyEvent) {
        let disco_count = self
            .detail_artist
            .as_ref()
            .map(|a| a.discography.len())
            .unwrap_or(0);

        match key.code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => {
                self.pop_view();
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.push_view(View::Help),
            KeyCode::Char('j') | KeyCode::Down => {
                move_list_cursor(&mut self.detail_disco_state, disco_count, 1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                move_list_cursor(&mut self.detail_disco_state, disco_count, -1);
            }
            KeyCode::Char('G') => jump_to_end(&mut self.detail_disco_state, disco_count),
            KeyCode::Char('g') => {
                if self.g_pressed {
                    jump_to_start(&mut self.detail_disco_state, disco_count);
                    self.g_pressed = false;
                } else {
                    self.g_pressed = true;
                }
            }
            KeyCode::Enter => {
                // Open selected album
                if let Some(artist) = &self.detail_artist {
                    if let Some(idx) = self.detail_disco_state.selected() {
                        if let Some(item) = artist.discography.get(idx) {
                            self.pending_album_url = Some(item.url.clone());
                        }
                    }
                }
            }
            KeyCode::Char('p') => self.toggle_pause(),
            KeyCode::Char('n') => self.play_next_in_queue(),
            KeyCode::Char('N') => self.play_prev_in_queue(),
            _ => {}
        }
        if key.code != KeyCode::Char('g') {
            self.g_pressed = false;
        }
    }

    fn handle_queue_key(&mut self, key: KeyEvent) {
        let len = self.queue.len();
        match key.code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => {
                self.pop_view();
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.push_view(View::Help),
            KeyCode::Char('j') | KeyCode::Down => {
                move_list_cursor(&mut self.queue_state, len, 1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                move_list_cursor(&mut self.queue_state, len, -1);
            }
            KeyCode::Char('G') => jump_to_end(&mut self.queue_state, len),
            KeyCode::Char('g') => {
                if self.g_pressed {
                    jump_to_start(&mut self.queue_state, len);
                    self.g_pressed = false;
                } else {
                    self.g_pressed = true;
                }
            }
            KeyCode::Enter => {
                // Jump to and play the selected queue item
                if let Some(idx) = self.queue_state.selected() {
                    self.play_queue_index(idx);
                }
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                if let Some(idx) = self.queue_state.selected() {
                    self.queue.remove(idx);
                    // Adjust cursor
                    if self.queue.is_empty() {
                        self.queue_state.select(None);
                    } else if idx >= self.queue.len() {
                        self.queue_state.select(Some(self.queue.len() - 1));
                    }
                }
            }
            KeyCode::Char('c') => {
                self.queue.clear();
                self.queue_state.select(None);
                self.status_msg = "Queue cleared".to_string();
            }
            KeyCode::Char('p') => self.toggle_pause(),
            KeyCode::Char('n') => self.play_next_in_queue(),
            KeyCode::Char('N') => self.play_prev_in_queue(),
            _ => {}
        }
        if key.code != KeyCode::Char('g') {
            self.g_pressed = false;
        }
    }

    fn handle_home_key(&mut self, key: KeyEvent) {
        // Ctrl+D / Ctrl+U for half-page scroll
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') => {
                    self.move_active_cursor(10);
                    return;
                }
                KeyCode::Char('u') => {
                    self.move_active_cursor(-10);
                    return;
                }
                _ => {}
            }
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.push_view(View::Help),
            KeyCode::Char('/') => {
                self.input_mode = InputMode::Search;
                self.search_input.clear();
            }
            KeyCode::Tab => {
                self.home_tab = self.home_tab.next();
            }
            KeyCode::BackTab => {
                self.home_tab = self.home_tab.prev();
            }
            KeyCode::Char('1') => self.home_tab = HomeTab::Daily,
            KeyCode::Char('2') => self.home_tab = HomeTab::Discover,
            KeyCode::Char('3') => self.home_tab = HomeTab::Collection,
            KeyCode::Char('4') => self.home_tab = HomeTab::Wishlist,

            // Navigation
            KeyCode::Char('j') | KeyCode::Down => self.move_active_cursor(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_active_cursor(-1),
            KeyCode::Char('G') => {
                let len = self.active_list_len();
                let state = self.active_list_state_mut();
                jump_to_end(state, len);
            }
            KeyCode::Char('g') => {
                if self.g_pressed {
                    let len = self.active_list_len();
                    let state = self.active_list_state_mut();
                    jump_to_start(state, len);
                    self.g_pressed = false;
                } else {
                    self.g_pressed = true;
                }
            }

            // Open selected item
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
                self.open_selected();
            }

            // Playback
            KeyCode::Char('p') => self.toggle_pause(),
            KeyCode::Char('n') => self.play_next_in_queue(),
            KeyCode::Char('N') => self.play_prev_in_queue(),

            // Queue
            KeyCode::Char('a') => self.queue_selected(),
            KeyCode::Char('Q') => self.push_view(View::QueueView),

            // Discover filters
            KeyCode::Char('f') => {
                if self.home_tab == HomeTab::Discover && self.discover_options.is_some() {
                    self.filter_state.select(Some(self.discover_genre_idx));
                    self.input_mode = InputMode::FilterGenre;
                }
            }
            KeyCode::Char('s') => {
                if self.home_tab == HomeTab::Discover && self.discover_options.is_some() {
                    self.filter_state.select(Some(self.discover_sort_idx));
                    self.input_mode = InputMode::FilterSort;
                }
            }

            // Escape clears search overlay
            KeyCode::Esc => {
                if self.showing_search {
                    self.showing_search = false;
                }
            }

            _ => {}
        }

        if key.code != KeyCode::Char('g') {
            self.g_pressed = false;
        }
    }

    // ── Cursor / List Helpers ─────────────────────────────

    fn active_list_len(&self) -> usize {
        match self.home_tab {
            HomeTab::Daily => self.daily_articles.len(),
            HomeTab::Discover => {
                if self.showing_search {
                    self.search_results.len()
                } else {
                    self.discover_items.len()
                }
            }
            HomeTab::Collection => self.collection_items.len(),
            HomeTab::Wishlist => self.wishlist_items.len(),
        }
    }

    fn active_list_state_mut(&mut self) -> &mut ListState {
        match self.home_tab {
            HomeTab::Daily => &mut self.daily_state,
            HomeTab::Discover => {
                if self.showing_search {
                    &mut self.search_state
                } else {
                    &mut self.discover_state
                }
            }
            HomeTab::Collection => &mut self.collection_state,
            HomeTab::Wishlist => &mut self.wishlist_state,
        }
    }

    fn move_active_cursor(&mut self, delta: i32) {
        let len = self.active_list_len();
        let state = self.active_list_state_mut();
        move_list_cursor(state, len, delta);
    }

    fn get_selected_url(&self) -> Option<String> {
        match self.home_tab {
            HomeTab::Daily => {
                let idx = self.daily_state.selected()?;
                Some(self.daily_articles.get(idx)?.url.clone())
            }
            HomeTab::Discover => {
                if self.showing_search {
                    let idx = self.search_state.selected()?;
                    Some(self.search_results.get(idx)?.url.clone())
                } else {
                    let idx = self.discover_state.selected()?;
                    Some(self.discover_items.get(idx)?.url.clone())
                }
            }
            HomeTab::Collection => {
                let idx = self.collection_state.selected()?;
                Some(self.collection_items.get(idx)?.url.clone())
            }
            HomeTab::Wishlist => {
                let idx = self.wishlist_state.selected()?;
                Some(self.wishlist_items.get(idx)?.url.clone())
            }
        }
    }

    fn open_selected(&mut self) {
        if let Some(url) = self.get_selected_url() {
            // Decide whether to open as album or try to detect type
            if self.home_tab == HomeTab::Discover
                && self.showing_search
            {
                if let Some(idx) = self.search_state.selected() {
                    if let Some(r) = self.search_results.get(idx) {
                        match r.result_type.as_str() {
                            "artist" | "label" => {
                                self.pending_artist_url = Some(url);
                                return;
                            }
                            _ => {}
                        }
                    }
                }
            }
            // Default: try to open as album
            self.pending_album_url = Some(url);
        }
    }

    fn queue_selected(&mut self) {
        // In discover or collection view, queue the album/track
        if let Some(url) = self.get_selected_url() {
            self.pending_play = Some(format!("queue:{}", url));
        }
    }

    // ── Playback ──────────────────────────────────────────

    fn toggle_pause(&mut self) {
        if self.now_playing_title.is_some() {
            let paused = self.cached_paused.unwrap_or(false);
            if paused {
                self.player.resume().ok();
                self.status_msg = "▶ Resumed".to_string();
                self.cached_paused = Some(false);
            } else {
                self.player.pause().ok();
                self.status_msg = "⏸ Paused".to_string();
                self.cached_paused = Some(true);
            }
        } else if let Some(url) = self.get_selected_url() {
            self.pending_play = Some(url);
        }
    }

    fn enqueue_album(&mut self, album: Album) {
        let items: Vec<QueueItem> = album
            .tracks
            .iter()
            .filter(|t| t.stream_url.is_some())
            .map(|t| QueueItem {
                name: t.name.clone(),
                artist: album.artist.name.clone(),
                stream_url: t.stream_url.clone().unwrap(),
                duration: t.duration,
                album_name: Some(album.name.clone()),
            })
            .collect();
        let count = items.len();
        self.queue.push_many(items);
        if !self.queue.is_empty() && self.queue_state.selected().is_none() {
            self.queue_state.select(Some(0));
        }
        self.status_msg = format!("Added {} tracks to queue", count);
    }

    fn play_queue_index(&mut self, idx: usize) {
        if let Some(item) = self.queue.jump(idx) {
            let title = format!("{} — {}", item.name, item.artist);
            let url = item.stream_url.clone();
            if self.player.play(&url, Some(&title)).is_ok() {
                self.now_playing_title = Some(title.clone());
                self.status_msg = format!("▶ {}", title);
            }
        }
    }

    fn play_next_in_queue(&mut self) {
        if self.queue.has_next() {
            let next_idx = self.queue.current_index().map(|i| i + 1).unwrap_or(0);
            self.play_queue_index(next_idx);
            self.queue_state.select(Some(next_idx));
        } else {
            self.status_msg = "End of queue".to_string();
        }
    }

    fn play_prev_in_queue(&mut self) {
        if self.queue.has_prev() {
            let prev_idx = self.queue.current_index().map(|i| i - 1).unwrap_or(0);
            self.play_queue_index(prev_idx);
            self.queue_state.select(Some(prev_idx));
        } else {
            self.status_msg = "Start of queue".to_string();
        }
    }

    async fn play_url(&mut self, url: &str) {
        self.status_msg = format!("Loading: {}…", url);

        if let Ok(album) = scrape::album::get_album_info(&self.client, url).await {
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
            match self.player.play(track.stream_url.as_ref().unwrap(), Some(&title)) {
                Ok(_) => {
                    self.status_msg = format!("▶ {}", title);
                    self.now_playing_title = Some(title);
                }
                Err(e) => self.status_msg = format!("Play error: {}", e),
            }
            return;
        }

        if let Ok(track) = scrape::track::get_track_info(&self.client, url).await {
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
            return;
        }

        self.status_msg = format!("Could not play: {}", url);
    }

    async fn load_album_detail(&mut self, url: &str) {
        self.status_msg = format!("Loading album…");
        match scrape::album::get_album_info(&self.client, url).await {
            Ok(album) => {
                let track_count = album.tracks.len();
                self.detail_album = Some(album);
                self.detail_track_state = ListState::default();
                if track_count > 0 {
                    self.detail_track_state.select(Some(0));
                }
                self.push_view(View::AlbumDetail);
                self.status_msg = "Enter play track · a queue album · Esc back".to_string();
            }
            Err(e) => {
                self.status_msg = format!("Album error: {}", e);
            }
        }
    }

    async fn load_artist_detail(&mut self, url: &str) {
        self.status_msg = "Loading artist…".to_string();
        match scrape::artist::get_artist_info(&self.client, url).await {
            Ok(info) => {
                let disco_count = info.discography.len();
                self.detail_artist = Some(info);
                self.detail_disco_state = ListState::default();
                if disco_count > 0 {
                    self.detail_disco_state.select(Some(0));
                }
                self.push_view(View::ArtistDetail);
                self.status_msg = "Enter open album · Esc back".to_string();
            }
            Err(e) => {
                self.status_msg = format!("Artist error: {}", e);
            }
        }
    }

    fn update_playback_cache(&mut self) {
        if self.now_playing_title.is_none() {
            return;
        }
        // Only check every 500ms to avoid spamming IPC
        if self.last_progress_check.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_progress_check = Instant::now();

        if let Some(np) = self.player.get_now_playing() {
            self.cached_position = np.position;
            self.cached_duration = np.duration;
            self.cached_paused = Some(np.paused);

            // Auto-advance queue when track ends
            if let (Some(pos), Some(dur)) = (np.position, np.duration) {
                if dur > 0.0 && pos >= dur - 0.5 && self.queue.has_next() {
                    self.play_next_in_queue();
                }
            }
        } else {
            // mpv process may have ended
            self.cached_position = None;
            self.cached_duration = None;
            self.cached_paused = None;
        }
    }

    // ── Rendering ─────────────────────────────────────────

    fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();

        // Main layout: header + body + player bar
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // tab bar
                Constraint::Min(5),   // body
                Constraint::Length(3), // now playing + progress
                Constraint::Length(1), // status bar
            ])
            .split(area);

        self.render_tab_bar(frame, chunks[0]);

        match self.current_view() {
            View::Home => self.render_home(frame, chunks[1]),
            View::AlbumDetail => self.render_album_detail(frame, chunks[1]),
            View::ArtistDetail => self.render_artist_detail(frame, chunks[1]),
            View::QueueView => self.render_queue_view(frame, chunks[1]),
            View::Help => {
                // Render home underneath, then overlay
                self.render_home(frame, chunks[1]);
            }
        }

        self.render_now_playing(frame, chunks[2]);
        self.render_status_bar(frame, chunks[3]);

        // Overlay popups
        if *self.current_view() == View::Help {
            self.render_help_overlay(frame, area);
        }
        if self.input_mode == InputMode::FilterGenre {
            self.render_filter_popup(frame, area, "Genre", true);
        }
        if self.input_mode == InputMode::FilterSort {
            self.render_filter_popup(frame, area, "Sort", false);
        }
    }

    fn render_tab_bar(&self, frame: &mut Frame, area: Rect) {
        let mut spans = vec![Span::raw("  ")];
        for (i, tab) in HomeTab::all().iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled(" │ ", theme::item_secondary()));
            }
            let label = format!("{} {} ", tab.icon(), tab.label());
            if *tab == self.home_tab && *self.current_view() == View::Home {
                spans.push(Span::styled(label, theme::tab_active()));
            } else {
                spans.push(Span::styled(label, theme::tab_inactive()));
            }
        }
        // Right-aligned queue indicator
        let queue_info = if self.queue.is_empty() {
            String::new()
        } else {
            format!(
                "  ♫ {} tracks",
                self.queue.len()
            )
        };
        if !queue_info.is_empty() {
            // Pad to right
            let used: usize = spans.iter().map(|s| s.width()).sum();
            let remaining = (area.width as usize).saturating_sub(used + queue_info.len());
            spans.push(Span::raw(" ".repeat(remaining)));
            spans.push(Span::styled(queue_info, theme::now_playing()));
        }

        let line = Line::from(spans);
        let bar = Paragraph::new(line).style(Style::default().bg(Color::Rgb(25, 25, 35)));
        frame.render_widget(bar, area);
    }

    fn render_home(&mut self, frame: &mut Frame, area: Rect) {
        match self.home_tab {
            HomeTab::Daily => self.render_daily_panel(frame, area),
            HomeTab::Discover => self.render_discover_panel(frame, area),
            HomeTab::Collection => self.render_collection_panel(frame, area),
            HomeTab::Wishlist => self.render_wishlist_panel(frame, area),
        }
    }

    fn render_daily_panel(&mut self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .daily_articles
            .iter()
            .map(|a| {
                let cat = a.category.as_deref().unwrap_or("");
                let line = if cat.is_empty() {
                    Line::from(Span::styled(&a.title, theme::item_primary()))
                } else {
                    Line::from(vec![
                        Span::styled(format!(" {} ", cat), theme::tag()),
                        Span::raw(" "),
                        Span::styled(&a.title, theme::item_primary()),
                    ])
                };
                ListItem::new(line)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .title(" 📰 Bandcamp Daily ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol("  ▸ ");

        frame.render_stateful_widget(list, area, &mut self.daily_state);

        // Scrollbar
        if self.daily_articles.len() > area.height as usize {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(theme::border_active());
            let mut sb_state = ScrollbarState::new(self.daily_articles.len())
                .position(self.daily_state.selected().unwrap_or(0));
            frame.render_stateful_widget(scrollbar, area, &mut sb_state);
        }
    }

    fn render_discover_panel(&mut self, frame: &mut Frame, area: Rect) {
        if self.showing_search {
            // Search results
            let items: Vec<ListItem> = self
                .search_results
                .iter()
                .map(|r| {
                    let type_span = match r.result_type.as_str() {
                        "artist" | "label" => {
                            Span::styled(format!(" {} ", r.result_type), Style::default().fg(theme::CYAN))
                        }
                        "album" => {
                            Span::styled(format!(" {} ", r.result_type), Style::default().fg(theme::GREEN))
                        }
                        "track" => {
                            Span::styled(format!(" {} ", r.result_type), Style::default().fg(theme::GOLD))
                        }
                        _ => Span::styled(format!(" {} ", r.result_type), theme::item_secondary()),
                    };
                    let artist = r.artist.as_deref().unwrap_or("");
                    let name_part = if artist.is_empty() {
                        Span::styled(&r.name, theme::item_primary())
                    } else {
                        Span::styled(format!("{} — {}", r.name, artist), theme::item_primary())
                    };
                    ListItem::new(Line::from(vec![type_span, Span::raw(" "), name_part]))
                })
                .collect();

            let title = format!(" 🔎 \"{}\" ({} results) ", self.search_input, self.search_results.len());
            let list = List::new(items)
                .block(
                    Block::default()
                        .title(title)
                        .title_style(theme::title())
                        .borders(Borders::ALL)
                        .border_style(theme::border_active()),
                )
                .highlight_style(theme::highlight())
                .highlight_symbol("  ▸ ");
            frame.render_stateful_widget(list, area, &mut self.search_state);
        } else {
            // Discover items
            let genre_label = self.current_genre_label();
            let sort_label = self.current_sort_label();
            let title = format!(
                " 🔍 Discover — {} / {} [f]ilter [s]ort ",
                genre_label, sort_label
            );

            let items: Vec<ListItem> = self
                .discover_items
                .iter()
                .map(|a| {
                    let line = Line::from(vec![
                        Span::styled(&a.name, theme::item_primary()),
                        Span::styled(" — ", theme::item_secondary()),
                        Span::styled(&a.artist.name, theme::item_secondary()),
                    ]);
                    ListItem::new(line)
                })
                .collect();

            let list = List::new(items)
                .block(
                    Block::default()
                        .title(title)
                        .title_style(theme::title())
                        .borders(Borders::ALL)
                        .border_style(theme::border_active()),
                )
                .highlight_style(theme::highlight())
                .highlight_symbol("  ▸ ");
            frame.render_stateful_widget(list, area, &mut self.discover_state);

            if self.discover_items.len() > area.height as usize {
                let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(None)
                    .end_symbol(None)
                    .thumb_style(theme::border_active());
                let mut sb_state = ScrollbarState::new(self.discover_items.len())
                    .position(self.discover_state.selected().unwrap_or(0));
                frame.render_stateful_widget(scrollbar, area, &mut sb_state);
            }
        }
    }

    fn render_collection_panel(&mut self, frame: &mut Frame, area: Rect) {
        if config::get_cookie().is_none() {
            let msg = Paragraph::new("\n  Not authenticated.\n\n  Run: bc auth --set <cookie>")
                .style(theme::item_secondary())
                .block(
                    Block::default()
                        .title(" 📦 Collection ")
                        .title_style(theme::title())
                        .borders(Borders::ALL)
                        .border_style(theme::border_active()),
                );
            frame.render_widget(msg, area);
            return;
        }

        let items: Vec<ListItem> = self
            .collection_items
            .iter()
            .map(|a| {
                ListItem::new(Line::from(vec![
                    Span::styled(&a.name, theme::item_primary()),
                    Span::styled(" — ", theme::item_secondary()),
                    Span::styled(&a.artist.name, theme::item_secondary()),
                ]))
            })
            .collect();

        let title = format!(" 📦 Collection ({}) ", self.collection_items.len());
        let list = List::new(items)
            .block(
                Block::default()
                    .title(title)
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol("  ▸ ");
        frame.render_stateful_widget(list, area, &mut self.collection_state);
    }

    fn render_wishlist_panel(&mut self, frame: &mut Frame, area: Rect) {
        if config::get_cookie().is_none() {
            let msg = Paragraph::new("\n  Not authenticated.\n\n  Run: bc auth --set <cookie>")
                .style(theme::item_secondary())
                .block(
                    Block::default()
                        .title(" 💜 Wishlist ")
                        .title_style(theme::title())
                        .borders(Borders::ALL)
                        .border_style(theme::border_active()),
                );
            frame.render_widget(msg, area);
            return;
        }

        let items: Vec<ListItem> = self
            .wishlist_items
            .iter()
            .map(|a| {
                ListItem::new(Line::from(vec![
                    Span::styled(&a.name, theme::item_primary()),
                    Span::styled(" — ", theme::item_secondary()),
                    Span::styled(&a.artist.name, theme::item_secondary()),
                ]))
            })
            .collect();

        let title = format!(" 💜 Wishlist ({}) ", self.wishlist_items.len());
        let list = List::new(items)
            .block(
                Block::default()
                    .title(title)
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol("  ▸ ");
        frame.render_stateful_widget(list, area, &mut self.wishlist_state);
    }

    fn render_album_detail(&mut self, frame: &mut Frame, area: Rect) {
        let album = match &self.detail_album {
            Some(a) => a,
            None => return,
        };

        // Split: info on left, tracklist on right
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
            .split(area);

        // Album info panel
        let mut info_lines = vec![
            Line::from(Span::styled(&album.name, theme::title())),
            Line::from(Span::styled(
                format!("by {}", album.artist.name),
                theme::item_secondary(),
            )),
            Line::from(""),
        ];
        if let Some(ref date) = album.release_date {
            info_lines.push(Line::from(vec![
                Span::styled("Released: ", theme::item_secondary()),
                Span::styled(date, theme::item_primary()),
            ]));
        }
        if !album.tags.is_empty() {
            info_lines.push(Line::from(""));
            let tag_spans: Vec<Span> = album
                .tags
                .iter()
                .flat_map(|t| {
                    vec![
                        Span::styled(format!(" {} ", t), theme::tag()),
                        Span::raw(" "),
                    ]
                })
                .collect();
            info_lines.push(Line::from(tag_spans));
        }
        if let Some(ref desc) = album.description {
            info_lines.push(Line::from(""));
            // Truncate description
            let truncated = if desc.len() > 500 {
                format!("{}…", &desc[..500])
            } else {
                desc.clone()
            };
            info_lines.push(Line::from(Span::styled(truncated, theme::item_secondary())));
        }

        let streamable_count = album.tracks.iter().filter(|t| t.stream_url.is_some()).count();
        info_lines.push(Line::from(""));
        info_lines.push(Line::from(Span::styled(
            format!("{} tracks ({} streamable)", album.tracks.len(), streamable_count),
            theme::item_secondary(),
        )));

        let info = Paragraph::new(info_lines)
            .block(
                Block::default()
                    .title(" Album Info ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active())
                    .padding(ratatui::widgets::Padding::new(1, 1, 1, 0)),
            )
            .wrap(Wrap { trim: false });
        frame.render_widget(info, chunks[0]);

        // Tracklist
        let items: Vec<ListItem> = album
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let num = format!("{:>2}. ", i + 1);
                let dur = t
                    .duration
                    .map(|d| {
                        let m = (d / 60.0) as u32;
                        let s = (d % 60.0) as u32;
                        format!(" {}:{:02}", m, s)
                    })
                    .unwrap_or_default();

                let icon = if t.stream_url.is_some() { "▶ " } else { "○ " };
                let icon_style = if t.stream_url.is_some() {
                    theme::track_streamable()
                } else {
                    theme::track_locked()
                };

                // Highlight if currently playing
                let is_playing = self
                    .now_playing_title
                    .as_ref()
                    .map(|np| np.contains(&t.name))
                    .unwrap_or(false);

                let name_style = if is_playing {
                    theme::now_playing()
                } else {
                    theme::item_primary()
                };

                ListItem::new(Line::from(vec![
                    Span::styled(num, theme::track_number()),
                    Span::styled(icon, icon_style),
                    Span::styled(&t.name, name_style),
                    Span::styled(dur, theme::duration()),
                ]))
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .title(" Tracklist ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol(" ▸ ");
        frame.render_stateful_widget(list, chunks[1], &mut self.detail_track_state);
    }

    fn render_artist_detail(&mut self, frame: &mut Frame, area: Rect) {
        let artist = match &self.detail_artist {
            Some(a) => a,
            None => return,
        };

        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
            .split(area);

        // Artist info
        let mut info_lines = vec![
            Line::from(Span::styled(&artist.name, theme::title())),
            Line::from(""),
        ];
        if let Some(ref loc) = artist.location {
            info_lines.push(Line::from(Span::styled(
                format!("📍 {}", loc),
                theme::item_secondary(),
            )));
        }
        if let Some(ref desc) = artist.description {
            info_lines.push(Line::from(""));
            let truncated = if desc.len() > 600 {
                format!("{}…", &desc[..600])
            } else {
                desc.clone()
            };
            info_lines.push(Line::from(Span::styled(truncated, theme::item_secondary())));
        }
        info_lines.push(Line::from(""));
        info_lines.push(Line::from(Span::styled(
            format!("{} releases", artist.discography.len()),
            theme::item_secondary(),
        )));

        let info = Paragraph::new(info_lines)
            .block(
                Block::default()
                    .title(" Artist ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active())
                    .padding(ratatui::widgets::Padding::new(1, 1, 1, 0)),
            )
            .wrap(Wrap { trim: false });
        frame.render_widget(info, chunks[0]);

        // Discography
        let items: Vec<ListItem> = artist
            .discography
            .iter()
            .map(|d| {
                let type_label = match d.item_type.as_str() {
                    "album" => Span::styled(" album ", Style::default().fg(theme::GREEN)),
                    "track" => Span::styled(" track ", Style::default().fg(theme::GOLD)),
                    _ => Span::styled(format!(" {} ", d.item_type), theme::item_secondary()),
                };
                ListItem::new(Line::from(vec![
                    type_label,
                    Span::raw(" "),
                    Span::styled(&d.name, theme::item_primary()),
                ]))
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .title(" Discography ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol("  ▸ ");
        frame.render_stateful_widget(list, chunks[1], &mut self.detail_disco_state);
    }

    fn render_queue_view(&mut self, frame: &mut Frame, area: Rect) {
        let current_idx = self.queue.current_index();

        let items: Vec<ListItem> = self
            .queue
            .items()
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let prefix = if Some(i) == current_idx {
                    Span::styled("▶ ", theme::now_playing())
                } else {
                    Span::styled("  ", theme::item_secondary())
                };
                let dur = item
                    .duration
                    .map(|d| {
                        let m = (d / 60.0) as u32;
                        let s = (d % 60.0) as u32;
                        format!(" {}:{:02}", m, s)
                    })
                    .unwrap_or_default();

                let name_style = if Some(i) == current_idx {
                    theme::now_playing()
                } else {
                    theme::item_primary()
                };

                ListItem::new(Line::from(vec![
                    prefix,
                    Span::styled(&item.name, name_style),
                    Span::styled(" — ", theme::item_secondary()),
                    Span::styled(&item.artist, theme::item_secondary()),
                    Span::styled(dur, theme::duration()),
                ]))
            })
            .collect();

        let title = format!(" ♫ Queue ({} tracks) ", self.queue.len());
        let list = List::new(items)
            .block(
                Block::default()
                    .title(title)
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol("  ▸ ");
        frame.render_stateful_widget(list, area, &mut self.queue_state);
    }

    fn render_now_playing(&mut self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(Color::Rgb(50, 50, 60)));

        let inner = block.inner(area);
        frame.render_widget(block, area);

        if let Some(ref title) = self.now_playing_title {
            let paused = self.cached_paused.unwrap_or(false);
            let pos = self.cached_position.unwrap_or(0.0);
            let dur = self.cached_duration.unwrap_or(0.0);

            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1), Constraint::Length(1)])
                .split(inner);

            // Track info line
            let icon = if paused { "⏸ " } else { "▶ " };
            let style = if paused {
                theme::now_playing_paused()
            } else {
                theme::now_playing()
            };

            let pos_str = format_time(pos);
            let dur_str = format_time(dur);
            let time_str = format!("  {}/{}", pos_str, dur_str);

            let queue_info = if !self.queue.is_empty() {
                let cur = self.queue.current_index().map(|i| i + 1).unwrap_or(0);
                format!("  [{}/{}]", cur, self.queue.len())
            } else {
                String::new()
            };

            let info_line = Line::from(vec![
                Span::raw("  "),
                Span::styled(icon, style),
                Span::styled(title, style),
                Span::styled(time_str, theme::duration()),
                Span::styled(queue_info, theme::item_secondary()),
            ]);
            frame.render_widget(Paragraph::new(info_line), chunks[0]);

            // Progress bar
            if dur > 0.0 {
                let ratio = (pos / dur).clamp(0.0, 1.0);
                let gauge = Gauge::default()
                    .ratio(ratio)
                    .gauge_style(theme::progress_bar_filled())
                    .label("")
                    .use_unicode(true);
                frame.render_widget(gauge, chunks[1]);
            }
        } else {
            let line = Line::from(vec![
                Span::raw("  "),
                Span::styled("▶ Nothing playing", theme::item_secondary()),
            ]);
            frame.render_widget(Paragraph::new(line), inner);
        }
    }

    fn render_status_bar(&self, frame: &mut Frame, area: Rect) {
        let line = if self.input_mode == InputMode::Search {
            Line::from(vec![
                Span::styled("  /", theme::search_active()),
                Span::styled(&self.search_input, theme::search_active()),
                Span::styled("█", theme::search_active()),
            ])
        } else {
            Line::from(Span::styled(
                format!("  {}", self.status_msg),
                theme::status(),
            ))
        };
        let bar = Paragraph::new(line).style(Style::default().bg(Color::Rgb(20, 20, 28)));
        frame.render_widget(bar, area);
    }

    fn render_help_overlay(&self, frame: &mut Frame, area: Rect) {
        let popup_width = 60u16.min(area.width.saturating_sub(4));
        let popup_height = 30u16.min(area.height.saturating_sub(4));
        let popup_area = centered_rect(popup_width, popup_height, area);

        frame.render_widget(Clear, popup_area);

        let sections = vec![
            ("Navigation", vec![
                ("j/k, ↑/↓", "Move up/down"),
                ("gg", "Jump to top"),
                ("G", "Jump to bottom"),
                ("Ctrl+d/u", "Half-page down/up"),
                ("Tab / Shift+Tab", "Next/prev tab"),
                ("1-4", "Jump to tab"),
                ("Enter, l, →", "Open selected"),
                ("Esc, h, ←", "Go back"),
            ]),
            ("Playback", vec![
                ("p", "Play / pause"),
                ("n", "Next track in queue"),
                ("N", "Previous track in queue"),
            ]),
            ("Queue", vec![
                ("a", "Add to queue"),
                ("Q", "Open queue view"),
                ("d", "Remove from queue (in queue view)"),
                ("c", "Clear queue (in queue view)"),
            ]),
            ("Discover", vec![
                ("f", "Filter by genre"),
                ("s", "Sort by"),
            ]),
            ("General", vec![
                ("/", "Search"),
                ("?", "Toggle help"),
                ("q", "Quit"),
            ]),
        ];

        let mut lines = vec![
            Line::from(Span::styled(
                " ⌨  Keyboard Shortcuts",
                Style::default()
                    .fg(theme::CYAN)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
        ];

        for (section, bindings) in &sections {
            lines.push(Line::from(Span::styled(
                format!("  {}", section),
                theme::help_section(),
            )));
            for (key, desc) in bindings {
                lines.push(Line::from(vec![
                    Span::styled(format!("    {:16}", key), theme::help_key()),
                    Span::styled(*desc, theme::help_desc()),
                ]));
            }
            lines.push(Line::from(""));
        }

        let help = Paragraph::new(lines).block(
            Block::default()
                .title(" Help ")
                .title_style(theme::title())
                .borders(Borders::ALL)
                .border_style(theme::border_active())
                .style(Style::default().bg(theme::BG_POPUP)),
        );
        frame.render_widget(help, popup_area);
    }

    fn render_filter_popup(&mut self, frame: &mut Frame, area: Rect, label: &str, is_genre: bool) {
        let opts = match &self.discover_options {
            Some(o) => o,
            None => return,
        };

        let items: Vec<ListItem> = if is_genre {
            let mut list = vec![ListItem::new(Span::styled(
                "  All Genres",
                theme::item_primary(),
            ))];
            list.extend(opts.genres.iter().map(|g| {
                ListItem::new(Span::styled(format!("  {}", g.name), theme::item_primary()))
            }));
            list
        } else {
            opts.sort_bys
                .iter()
                .map(|s| {
                    ListItem::new(Span::styled(format!("  {}", s.name), theme::item_primary()))
                })
                .collect()
        };

        let popup_height = (items.len() as u16 + 4).min(area.height.saturating_sub(4));
        let popup_width = 30u16.min(area.width.saturating_sub(4));
        let popup_area = centered_rect(popup_width, popup_height, area);

        frame.render_widget(Clear, popup_area);

        let list = List::new(items)
            .block(
                Block::default()
                    .title(format!(" {} ", label))
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active())
                    .style(Style::default().bg(theme::BG_POPUP)),
            )
            .highlight_style(theme::highlight())
            .highlight_symbol(" ▸ ");

        frame.render_stateful_widget(list, popup_area, &mut self.filter_state);
    }
}

// ── Helpers ───────────────────────────────────────────────

fn move_list_cursor(state: &mut ListState, len: usize, delta: i32) {
    if len == 0 {
        return;
    }
    let current = state.selected().unwrap_or(0) as i32;
    let next = (current + delta).clamp(0, len as i32 - 1) as usize;
    state.select(Some(next));
}

fn jump_to_start(state: &mut ListState, len: usize) {
    if len > 0 {
        state.select(Some(0));
    }
}

fn jump_to_end(state: &mut ListState, len: usize) {
    if len > 0 {
        state.select(Some(len - 1));
    }
}

fn format_time(seconds: f64) -> String {
    let total = seconds as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{}:{:02}", m, s)
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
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
        // Update playback progress cache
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
                // Queue the album instead of playing immediately
                let album_url = album_url.to_string();
                app.status_msg = "Queueing…".to_string();
                terminal.draw(|f| app.render(f))?;
                if let Ok(album) = scrape::album::get_album_info(&app.client, &album_url).await {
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
                    app.status_msg = format!("{} results for \"{}\"", app.search_results.len(), query);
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

                // Search triggered?
                if was_search
                    && app.input_mode == InputMode::Normal
                    && key.code == KeyCode::Enter
                    && !search_text.is_empty()
                {
                    pending_search = Some(search_text);
                }

                // Genre/sort filter changed?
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
