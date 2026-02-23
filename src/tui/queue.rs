/// Playback queue — tracks to play in order.
#[derive(Debug)]
pub struct QueueItem {
    pub name: String,
    pub artist: String,
    pub stream_url: String,
    pub duration: Option<f64>,
    pub album_name: Option<String>,
    pub album_url: Option<String>,
}

pub struct Queue {
    items: Vec<QueueItem>,
    current: Option<usize>,
}

impl Queue {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current: None,
        }
    }

    /// Add a track to the end of the queue.
    pub fn push(&mut self, item: QueueItem) {
        self.items.push(item);
        // If nothing is current, point to first item
        if self.current.is_none() && !self.items.is_empty() {
            self.current = Some(0);
        }
    }

    /// Add multiple tracks (e.g., full album).
    pub fn push_many(&mut self, items: Vec<QueueItem>) {
        let was_empty = self.items.is_empty();
        self.items.extend(items);
        if was_empty && !self.items.is_empty() {
            self.current = Some(0);
        }
    }

    /// Replace the entire queue with new items.
    pub fn replace(&mut self, items: Vec<QueueItem>) {
        self.items = items;
        self.current = if self.items.is_empty() {
            None
        } else {
            Some(0)
        };
    }

    /// Get the current track.
    pub fn current(&self) -> Option<&QueueItem> {
        self.current.and_then(|i| self.items.get(i))
    }

    /// Get current index.
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    /// Advance to next track. Returns it, or None if at end.
    pub fn next(&mut self) -> Option<&QueueItem> {
        if let Some(idx) = self.current {
            if idx + 1 < self.items.len() {
                self.current = Some(idx + 1);
                return self.items.get(idx + 1);
            }
        }
        None
    }

    /// Go back to previous track.
    pub fn prev(&mut self) -> Option<&QueueItem> {
        if let Some(idx) = self.current {
            if idx > 0 {
                self.current = Some(idx - 1);
                return self.items.get(idx - 1);
            }
        }
        None
    }

    /// Play a specific index in the queue.
    pub fn jump(&mut self, idx: usize) -> Option<&QueueItem> {
        if idx < self.items.len() {
            self.current = Some(idx);
            self.items.get(idx)
        } else {
            None
        }
    }

    /// Number of items in queue.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// All items in the queue.
    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }

    /// Clear the queue.
    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
    }

    /// Remove the item at the given index.
    pub fn remove(&mut self, idx: usize) {
        if idx >= self.items.len() {
            return;
        }
        self.items.remove(idx);
        if self.items.is_empty() {
            self.current = None;
        } else if let Some(cur) = self.current {
            if idx < cur {
                self.current = Some(cur - 1);
            } else if idx == cur && cur >= self.items.len() {
                self.current = Some(self.items.len() - 1);
            }
        }
    }

    /// Has a next track?
    pub fn has_next(&self) -> bool {
        self.current
            .map(|i| i + 1 < self.items.len())
            .unwrap_or(false)
    }

    /// Has a previous track?
    pub fn has_prev(&self) -> bool {
        self.current.map(|i| i > 0).unwrap_or(false)
    }
}
