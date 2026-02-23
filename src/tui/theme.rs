use ratatui::style::{Color, Modifier, Style};

// ── Brand Colors ──────────────────────────────────────────
pub const CYAN: Color = Color::Rgb(0, 200, 220);
pub const PINK: Color = Color::Rgb(255, 100, 130);
pub const GOLD: Color = Color::Rgb(255, 200, 60);
pub const GREEN: Color = Color::Rgb(100, 220, 120);
pub const DIM: Color = Color::Rgb(100, 100, 110);
pub const BG_HIGHLIGHT: Color = Color::Rgb(40, 42, 54);
pub const BG_POPUP: Color = Color::Rgb(30, 30, 40);
pub const WHITE: Color = Color::Rgb(220, 220, 230);
pub const RED: Color = Color::Rgb(255, 85, 85);

// ── Semantic Styles ───────────────────────────────────────
pub fn title() -> Style {
    Style::default().fg(CYAN).add_modifier(Modifier::BOLD)
}

pub fn title_inactive() -> Style {
    Style::default().fg(DIM)
}

pub fn border_active() -> Style {
    Style::default().fg(CYAN)
}

pub fn border_inactive() -> Style {
    Style::default().fg(DIM)
}

pub fn highlight() -> Style {
    Style::default()
        .bg(BG_HIGHLIGHT)
        .fg(WHITE)
        .add_modifier(Modifier::BOLD)
}

pub fn item_primary() -> Style {
    Style::default().fg(WHITE)
}

pub fn item_secondary() -> Style {
    Style::default().fg(DIM)
}

pub fn status() -> Style {
    Style::default().fg(DIM)
}

pub fn search_active() -> Style {
    Style::default().fg(GOLD)
}

pub fn now_playing() -> Style {
    Style::default().fg(GREEN)
}

pub fn now_playing_paused() -> Style {
    Style::default().fg(GOLD)
}

pub fn error() -> Style {
    Style::default().fg(RED)
}

pub fn tag() -> Style {
    Style::default().fg(CYAN)
}

pub fn track_number() -> Style {
    Style::default().fg(DIM)
}

pub fn track_streamable() -> Style {
    Style::default().fg(GREEN)
}

pub fn track_locked() -> Style {
    Style::default().fg(DIM)
}

pub fn duration() -> Style {
    Style::default().fg(DIM)
}

pub fn progress_bar_filled() -> Style {
    Style::default().fg(CYAN)
}

pub fn progress_bar_empty() -> Style {
    Style::default().fg(DIM)
}

pub fn help_key() -> Style {
    Style::default().fg(CYAN).add_modifier(Modifier::BOLD)
}

pub fn help_desc() -> Style {
    Style::default().fg(WHITE)
}

pub fn help_section() -> Style {
    Style::default().fg(GOLD).add_modifier(Modifier::BOLD)
}

pub fn tab_active() -> Style {
    Style::default().fg(CYAN).add_modifier(Modifier::BOLD)
}

pub fn tab_inactive() -> Style {
    Style::default().fg(DIM)
}
