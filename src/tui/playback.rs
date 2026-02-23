use std::time::Duration;

use crate::types::Album;

use super::app::{App, HomeTab};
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
        } else {
            // Nothing playing — try to play selected item
            if let Some(url) = self.get_selected_url_for_play() {
                self.pending_play = Some(url);
            }
        }
    }

    fn get_selected_url_for_play(&self) -> Option<String> {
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
                album_url: Some(album.url.clone()),
            })
            .collect();
        let count = items.len();
        self.queue.push_many(items);
        if !self.queue.is_empty() && self.queue_state.selected().is_none() {
            self.queue_state.select(Some(0));
        }
        self.status_msg = format!("Added {} tracks to queue", count);
    }

    /// Replace the queue with album tracks and start playing from `track_idx`
    /// (the index into album.tracks, not the queue). Tracks without stream URLs
    /// are skipped, so we map `track_idx` to the correct queue position.
    pub(super) fn play_album_from(&mut self, album: &Album, track_idx: usize) {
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
                album_url: Some(album.url.clone()),
            })
            .collect();

        if items.is_empty() {
            self.status_msg = "No streamable tracks".to_string();
            return;
        }

        self.queue.replace(items);

        // Map the album track index to the queue index (skipping tracks
        // without stream URLs).
        let queue_idx = album
            .tracks
            .iter()
            .take(track_idx)
            .filter(|t| t.stream_url.is_some())
            .count();

        self.play_queue_index(queue_idx);
        self.queue_state.select(Some(queue_idx));
    }

    pub(super) fn play_queue_index(&mut self, idx: usize) {
        if let Some(item) = self.queue.jump(idx) {
            let title = format!("{} — {}", item.name, item.artist);
            let url = item.stream_url.clone();
            let album_url = item.album_url.clone();
            if self.player.play(&url, Some(&title)).is_ok() {
                self.now_playing_title = Some(title.clone());
                self.now_playing_album_url = album_url;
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

            // Auto-advance queue when track ends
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
