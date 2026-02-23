use std::time::Duration;

use crate::scrape;
use crate::types::Album;

use super::app::App;
use super::queue::QueueItem;

impl App {
    pub(super) fn toggle_pause(&mut self) {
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
        } else if let Some(url) = self.get_selected_url_for_play() {
            self.pending_play = Some(url);
        }
    }

    /// Get selected URL without borrowing through key handler helpers.
    fn get_selected_url_for_play(&self) -> Option<String> {
        use super::app::HomeTab;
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

    pub(super) fn enqueue_album(&mut self, album: Album) {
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

    pub(super) fn play_queue_index(&mut self, idx: usize) {
        if let Some(item) = self.queue.jump(idx) {
            let title = format!("{} — {}", item.name, item.artist);
            let url = item.stream_url.clone();
            if self.player.play(&url, Some(&title)).is_ok() {
                self.now_playing_title = Some(title.clone());
                self.status_msg = format!("▶ {}", title);
            }
        }
    }

    pub(super) fn play_next_in_queue(&mut self) {
        if self.queue.has_next() {
            let next_idx = self.queue.current_index().map(|i| i + 1).unwrap_or(0);
            self.play_queue_index(next_idx);
            self.queue_state.select(Some(next_idx));
        } else {
            self.status_msg = "End of queue".to_string();
        }
    }

    pub(super) fn play_prev_in_queue(&mut self) {
        if self.queue.has_prev() {
            let prev_idx = self.queue.current_index().map(|i| i - 1).unwrap_or(0);
            self.play_queue_index(prev_idx);
            self.queue_state.select(Some(prev_idx));
        } else {
            self.status_msg = "Start of queue".to_string();
        }
    }

    pub(super) async fn play_url(&mut self, url: &str) {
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

    pub(super) async fn load_album_detail(&mut self, url: &str) {
        use super::app::View;
        use ratatui::widgets::ListState;

        self.status_msg = "Loading album…".to_string();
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

    pub(super) async fn load_artist_detail(&mut self, url: &str) {
        use super::app::View;
        use ratatui::widgets::ListState;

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

    pub(super) fn update_playback_cache(&mut self) {
        if self.now_playing_title.is_none() {
            return;
        }
        if self.last_progress_check.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_progress_check = std::time::Instant::now();

        if let Some(np) = self.player.get_now_playing() {
            self.cached_position = np.position;
            self.cached_duration = np.duration;
            self.cached_paused = Some(np.paused);

            if let (Some(pos), Some(dur)) = (np.position, np.duration) {
                if dur > 0.0 && pos >= dur - 0.5 && self.queue.has_next() {
                    self.play_next_in_queue();
                }
            }
        } else {
            self.cached_position = None;
            self.cached_duration = None;
            self.cached_paused = None;
        }
    }
}
