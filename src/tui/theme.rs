use ratatui::style::{Color, Modifier, Style};

// ── Palette ───────────────────────────────────────────────
// High-contrast palette optimized for dark terminal backgrounds.
// Primary text is near-white, secondary is mid-gray, accents pop.

pub const CYAN: Color = Color::Rgb(80, 220, 240);
pub const PINK: Color = Color::Rgb(255, 120, 150);
pub const GOLD: Color = Color::Rgb(255, 210, 90);
pub const GREEN: Color = Color::Rgb(120, 230, 140);
pub const BLUE: Color = Color::Rgb(130, 170, 255);
pub const DIM: Color = Color::Rgb(140, 145, 155);
pub const FAINT: Color = Color::Rgb(80, 85, 95);
pub const BG_HIGHLIGHT: Color = Color::Rgb(50, 55, 70);
pub const BG_POPUP: Color = Color::Rgb(32, 34, 46);
pub const WHITE: Color = Color::Rgb(240, 240, 248);
pub const RED: Color = Color::Rgb(255, 100, 100);

// ── Semantic Styles ───────────────────────────────────────

pub fn title() -> Style {
    Style::default().fg(CYAN).add_modifier(Modifier::BOLD)
}

pub fn title_inactive() -> Style {
    Style::default().fg(DIM)
}

pub fn border_active() -> Style {
    Style::default().fg(BLUE)
}

pub fn border_inactive() -> Style {
    Style::default().fg(FAINT)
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
    Style::default().fg(GOLD).add_modifier(Modifier::BOLD)
}

pub fn now_playing() -> Style {
    Style::default().fg(GREEN).add_modifier(Modifier::BOLD)
}

pub fn now_playing_paused() -> Style {
    Style::default().fg(GOLD)
}

pub fn error() -> Style {
    Style::default().fg(RED)
}

pub fn tag() -> Style {
    Style::default().fg(BLUE)
}

pub fn track_number() -> Style {
    Style::default().fg(DIM)
}

pub fn track_streamable() -> Style {
    Style::default().fg(GREEN)
}

pub fn track_locked() -> Style {
    Style::default().fg(FAINT)
}

pub fn duration() -> Style {
    Style::default().fg(DIM)
}

pub fn progress_bar_filled() -> Style {
    Style::default().fg(CYAN).bg(FAINT)
}

pub fn progress_bar_empty() -> Style {
    Style::default().fg(FAINT)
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
    Style::default()
        .fg(CYAN)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}

pub fn tab_inactive() -> Style {
    Style::default().fg(DIM)
}

pub fn loading() -> Style {
    Style::default().fg(GOLD).add_modifier(Modifier::ITALIC)
}

pub fn price_free() -> Style {
    Style::default().fg(GREEN).add_modifier(Modifier::BOLD)
}

pub fn price_nyp() -> Style {
    Style::default().fg(GOLD).add_modifier(Modifier::BOLD)
}

pub fn price_paid() -> Style {
    Style::default().fg(CYAN).add_modifier(Modifier::BOLD)
}

pub fn price_owned() -> Style {
    Style::default().fg(GREEN)
}
