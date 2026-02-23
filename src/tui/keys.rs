use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;
use std::time::{Duration, Instant};

use super::app::{App, HomeTab, InputMode, View};
use super::helpers::{jump_to_end, jump_to_start, move_list_cursor};

const G_TIMEOUT: Duration = Duration::from_secs(1);

impl App {
    pub(super) fn handle_key(&mut self, key: KeyEvent) {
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
                self.search_history_idx = None;
            }
            KeyCode::Enter => {
                self.input_mode = InputMode::Normal;
                self.search_history_idx = None;
            }
            KeyCode::Backspace => {
                self.search_input.pop();
                self.search_history_idx = None;
            }
            KeyCode::Up => {
                if !self.search_history.is_empty() {
                    let idx = match self.search_history_idx {
                        Some(i) => i.saturating_sub(1),
                        None => self.search_history.len() - 1,
                    };
                    self.search_history_idx = Some(idx);
                    self.search_input = self.search_history[idx].clone();
                }
            }
            KeyCode::Down => {
                if let Some(i) = self.search_history_idx {
                    if i + 1 < self.search_history.len() {
                        self.search_history_idx = Some(i + 1);
                        self.search_input = self.search_history[i + 1].clone();
                    } else {
                        self.search_history_idx = None;
                        self.search_input.clear();
                    }
                }
            }
            KeyCode::Char(c) => {
                self.search_input.push(c);
                self.search_history_idx = None;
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
                self.help_scroll_offset = 0;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.help_scroll_offset = self.help_scroll_offset.saturating_add(1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.help_scroll_offset = self.help_scroll_offset.saturating_sub(1);
            }
            KeyCode::Char('g') => self.help_scroll_offset = 0,
            KeyCode::Char('G') => self.help_scroll_offset = 30,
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
                if let Some(t) = self.g_pressed_at {
                    if t.elapsed() < G_TIMEOUT {
                        jump_to_start(&mut self.detail_track_state, track_count);
                    }
                    self.g_pressed_at = None;
                } else {
                    self.g_pressed_at = Some(Instant::now());
                }
            }
            KeyCode::Enter => {
                if let Some(album) = self.detail_album.clone() {
                    if let Some(idx) = self.detail_track_state.selected() {
                        if idx < album.tracks.len() {
                            self.play_album_from(&album, idx);
                        }
                    }
                }
            }
            KeyCode::Char('a') => {
                if let Some(album) = self.detail_album.clone() {
                    let msg =
                        format!("Queued {} tracks from {}", album.tracks.len(), album.name);
                    self.enqueue_album(album);
                    self.status_msg = msg;
                }
            }
            KeyCode::Char('n') => self.play_next_in_queue(),
            KeyCode::Char('N') => self.play_prev_in_queue(),
            KeyCode::Char('p') => self.toggle_pause(),
            KeyCode::Char('d') => {
                if let Some(album) = &self.detail_album {
                    if let Some(ref dl_url) = album.free_download_url {
                        self.pending_download =
                            Some((dl_url.clone(), album.name.clone()));
                        self.status_msg =
                            format!("Starting download: {}...", album.name);
                    } else if album.is_purchasable {
                        self.status_msg =
                            "Not free — press b to buy in browser".to_string();
                    } else {
                        self.status_msg = "Not available for download".to_string();
                    }
                }
            }
            KeyCode::Char('b') => {
                if let Some(album) = &self.detail_album {
                    self.pending_open_browser = Some(album.url.clone());
                }
            }
            _ => {}
        }
        if key.code != KeyCode::Char('g') {
            self.g_pressed_at = None;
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
                if let Some(t) = self.g_pressed_at {
                    if t.elapsed() < G_TIMEOUT {
                        jump_to_start(&mut self.detail_disco_state, disco_count);
                    }
                    self.g_pressed_at = None;
                } else {
                    self.g_pressed_at = Some(Instant::now());
                }
            }
            KeyCode::Enter => {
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
            self.g_pressed_at = None;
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
                if let Some(t) = self.g_pressed_at {
                    if t.elapsed() < G_TIMEOUT {
                        jump_to_start(&mut self.queue_state, len);
                    }
                    self.g_pressed_at = None;
                } else {
                    self.g_pressed_at = Some(Instant::now());
                }
            }
            KeyCode::Enter => {
                if let Some(idx) = self.queue_state.selected() {
                    self.play_queue_index(idx);
                }
            }
            KeyCode::Char('x') | KeyCode::Delete => {
                if let Some(idx) = self.queue_state.selected() {
                    self.queue.remove(idx);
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
            self.g_pressed_at = None;
        }
    }

    fn handle_home_key(&mut self, key: KeyEvent) {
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
                self.home_tab = HomeTab::Search;
                self.input_mode = InputMode::Search;
                self.search_input.clear();
                self.search_history_idx = None;
            }
            KeyCode::Tab => self.home_tab = self.home_tab.next(),
            KeyCode::BackTab => self.home_tab = self.home_tab.prev(),
            KeyCode::Char('1') => self.home_tab = HomeTab::Daily,
            KeyCode::Char('2') => self.home_tab = HomeTab::Discover,
            KeyCode::Char('3') => self.home_tab = HomeTab::Collection,
            KeyCode::Char('4') => self.home_tab = HomeTab::Wishlist,
            KeyCode::Char('5') => self.home_tab = HomeTab::Search,

            KeyCode::Char('j') | KeyCode::Down => self.move_active_cursor(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_active_cursor(-1),
            KeyCode::Char('G') => {
                let len = self.active_list_len();
                let state = self.active_list_state_mut();
                jump_to_end(state, len);
            }
            KeyCode::Char('g') => {
                if let Some(t) = self.g_pressed_at {
                    if t.elapsed() < G_TIMEOUT {
                        let len = self.active_list_len();
                        let state = self.active_list_state_mut();
                        jump_to_start(state, len);
                    }
                    self.g_pressed_at = None;
                } else {
                    self.g_pressed_at = Some(Instant::now());
                }
            }

            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => self.open_selected(),

            KeyCode::Char('p') => self.toggle_pause(),
            KeyCode::Char('n') => self.play_next_in_queue(),
            KeyCode::Char('N') => self.play_prev_in_queue(),

            KeyCode::Char('a') => self.queue_selected(),
            KeyCode::Char('Q') => self.push_view(View::QueueView),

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

            _ => {}
        }

        if key.code != KeyCode::Char('g') {
            self.g_pressed_at = None;
        }
    }

    // ── Cursor / List Helpers ─────────────────────────────

    pub(super) fn active_list_len(&self) -> usize {
        match self.home_tab {
            HomeTab::Daily => self.daily_articles.len(),
            HomeTab::Discover => self.discover_items.len(),
            HomeTab::Collection => self.collection_items.len(),
            HomeTab::Wishlist => self.wishlist_items.len(),
            HomeTab::Search => self.search_results.len(),
        }
    }

    pub(super) fn active_list_state_mut(&mut self) -> &mut ListState {
        match self.home_tab {
            HomeTab::Daily => &mut self.daily_state,
            HomeTab::Discover => &mut self.discover_state,
            HomeTab::Collection => &mut self.collection_state,
            HomeTab::Wishlist => &mut self.wishlist_state,
            HomeTab::Search => &mut self.search_state,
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
                let idx = self.discover_state.selected()?;
                Some(self.discover_items.get(idx)?.url.clone())
            }
            HomeTab::Collection => {
                let idx = self.collection_state.selected()?;
                Some(self.collection_items.get(idx)?.url.clone())
            }
            HomeTab::Wishlist => {
                let idx = self.wishlist_state.selected()?;
                Some(self.wishlist_items.get(idx)?.url.clone())
            }
            HomeTab::Search => {
                let idx = self.search_state.selected()?;
                Some(self.search_results.get(idx)?.url.clone())
            }
        }
    }

    fn open_selected(&mut self) {
        if let Some(url) = self.get_selected_url() {
            if self.home_tab == HomeTab::Search {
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
            self.pending_album_url = Some(url);
        }
    }

    fn queue_selected(&mut self) {
        if let Some(url) = self.get_selected_url() {
            self.pending_play = Some(format!("queue:{}", url));
        }
    }
}
