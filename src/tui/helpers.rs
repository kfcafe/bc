use ratatui::prelude::*;
use ratatui::widgets::ListState;

pub fn move_list_cursor(state: &mut ListState, len: usize, delta: i32) {
    if len == 0 {
        return;
    }
    let current = state.selected().unwrap_or(0) as i32;
    let next = (current + delta).clamp(0, len as i32 - 1) as usize;
    state.select(Some(next));
}

pub fn jump_to_start(state: &mut ListState, len: usize) {
    if len > 0 {
        state.select(Some(0));
    }
}

pub fn jump_to_end(state: &mut ListState, len: usize) {
    if len > 0 {
        state.select(Some(len - 1));
    }
}

pub fn format_time(seconds: f64) -> String {
    let total = seconds as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{}:{:02}", m, s)
}

pub fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}
