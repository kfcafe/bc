use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use std::time::Duration;

use crate::client::BandcampClient;
use crate::config;
use crate::player::Player;
use crate::scrape;
use crate::types::{Album, Article, DiscoverParams, SearchResult};

#[derive(PartialEq)]
enum Panel {
    Daily,
    Discover,
}

#[derive(PartialEq)]
enum Mode {
    Normal,
    Search,
}

struct App {
    mode: Mode,
    active_panel: Panel,
    search_input: String,

    daily_articles: Vec<Article>,
    discover_items: Vec<Album>,
    search_results: Vec<SearchResult>,
    showing_search: bool,

    daily_state: ListState,
    discover_state: ListState,

    player: Player,
    client: BandcampClient,
    status_msg: String,
    now_playing_title: Option<String>,
    pending_play: Option<String>,
    should_quit: bool,
}

impl App {
    fn new() -> Result<Self> {
        let cookie = config::get_cookie();
        let client = BandcampClient::new(cookie.as_deref())?;
        Ok(Self {
            mode: Mode::Normal,
            active_panel: Panel::Daily,
            search_input: String::new(),
            daily_articles: Vec::new(),
            discover_items: Vec::new(),
            search_results: Vec::new(),
            showing_search: false,
            daily_state: ListState::default(),
            discover_state: ListState::default(),
            player: Player::new(),
            client,
            status_msg: "Loading…".to_string(),
            now_playing_title: None,
            pending_play: None,
            should_quit: false,
        })
    }

    async fn load_initial_data(&mut self) {
        let default_params = DiscoverParams::default();
        let (daily, discover) = tokio::join!(
            scrape::daily::list_articles(&self.client, 1),
            scrape::discover::discover(&self.client, &default_params),
        );

        match daily {
            Ok(articles) => self.daily_articles = articles,
            Err(e) => self.status_msg = format!("Daily error: {}", e),
        }
        match discover {
            Ok(result) => self.discover_items = result.items,
            Err(e) => self.status_msg = format!("Discover error: {}", e),
        }

        if !self.daily_articles.is_empty() {
            self.daily_state.select(Some(0));
        }
        if !self.discover_items.is_empty() {
            self.discover_state.select(Some(0));
        }
        self.status_msg = "Ready — q quit · Tab switch · / search · Enter open · p play".to_string();
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match self.mode {
            Mode::Search => match key.code {
                KeyCode::Esc => {
                    self.mode = Mode::Normal;
                    self.search_input.clear();
                }
                KeyCode::Enter => {
                    self.mode = Mode::Normal;
                    // Search triggered async in main loop
                }
                KeyCode::Backspace => {
                    self.search_input.pop();
                }
                KeyCode::Char(c) => {
                    self.search_input.push(c);
                }
                _ => {}
            },
            Mode::Normal => match key.code {
                KeyCode::Char('q') => self.should_quit = true,
                KeyCode::Char('/') => {
                    self.mode = Mode::Search;
                    self.search_input.clear();
                }
                KeyCode::Tab => {
                    self.active_panel = if self.active_panel == Panel::Daily {
                        Panel::Discover
                    } else {
                        Panel::Daily
                    };
                }
                KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
                KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
                KeyCode::Enter => {
                    self.pending_play = self.get_selected_url();
                }
                KeyCode::Char('p') => {
                    if self.now_playing_title.is_some() {
                        if let Some(np) = self.player.get_now_playing() {
                            if np.paused {
                                self.player.resume().ok();
                                self.status_msg = "▶ Resumed".to_string();
                            } else {
                                self.player.pause().ok();
                                self.status_msg = "⏸ Paused".to_string();
                            }
                        }
                    } else {
                        // Nothing playing — treat p like Enter, play selected
                        self.pending_play = self.get_selected_url();
                    }
                }
                _ => {}
            },
        }
    }

    fn move_selection(&mut self, delta: i32) {
        match self.active_panel {
            Panel::Daily => {
                let len = self.daily_articles.len();
                if len == 0 {
                    return;
                }
                let current = self.daily_state.selected().unwrap_or(0) as i32;
                let next = (current + delta).clamp(0, len as i32 - 1) as usize;
                self.daily_state.select(Some(next));
            }
            Panel::Discover => {
                if self.showing_search {
                    let len = self.search_results.len();
                    if len == 0 {
                        return;
                    }
                    let current = self.discover_state.selected().unwrap_or(0) as i32;
                    let next = (current + delta).clamp(0, len as i32 - 1) as usize;
                    self.discover_state.select(Some(next));
                } else {
                    let len = self.discover_items.len();
                    if len == 0 {
                        return;
                    }
                    let current = self.discover_state.selected().unwrap_or(0) as i32;
                    let next = (current + delta).clamp(0, len as i32 - 1) as usize;
                    self.discover_state.select(Some(next));
                }
            }
        }
    }

    fn get_selected_url(&self) -> Option<String> {
        match self.active_panel {
            Panel::Daily => {
                let idx = self.daily_state.selected()?;
                Some(self.daily_articles.get(idx)?.url.clone())
            }
            Panel::Discover => {
                let idx = self.discover_state.selected()?;
                if self.showing_search {
                    Some(self.search_results.get(idx)?.url.clone())
                } else {
                    Some(self.discover_items.get(idx)?.url.clone())
                }
            }
        }
    }

    async fn play_url(&mut self, url: &str) {
        self.status_msg = format!("Loading: {}…", url);

        // Try as album first
        if let Ok(album) = scrape::album::get_album_info(&self.client, url).await {
            let streamable: Vec<_> = album
                .tracks
                .iter()
                .filter(|t| t.stream_url.is_some())
                .collect();

            if streamable.is_empty() {
                self.status_msg = "No streamable tracks on this album".to_string();
                return;
            }

            let track = &streamable[0];
            let title = format!("{} — {}", track.name, album.artist.name);
            match self.player.play(
                track.stream_url.as_ref().unwrap(),
                Some(&title),
            ) {
                Ok(_) => {
                    self.status_msg = format!("▶ {} — {}", track.name, album.artist.name);
                    self.now_playing_title = Some(title);
                }
                Err(e) => {
                    self.status_msg = format!("Play error: {}", e);
                }
            }
            return;
        }

        // Try as track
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
                    Err(e) => {
                        self.status_msg = format!("Play error: {}", e);
                    }
                }
            } else {
                self.status_msg = "No stream available for this track".to_string();
            }
            return;
        }

        self.status_msg = format!("Could not play: {}", url);
    }

    fn render(&mut self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // header
                Constraint::Min(5),   // main
                Constraint::Length(3), // footer
            ])
            .split(frame.area());

        // Header
        let header = Paragraph::new("  🎵 bc — Bandcamp Terminal Client")
            .style(Style::default().fg(Color::Cyan).bold())
            .block(Block::default().borders(Borders::BOTTOM));
        frame.render_widget(header, chunks[0]);

        // Main: two panels side by side
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[1]);

        // Daily panel
        let daily_border_style = if self.active_panel == Panel::Daily {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let daily_items: Vec<ListItem> = self
            .daily_articles
            .iter()
            .map(|a| {
                let cat = a.category.as_deref().unwrap_or("");
                let label = if cat.is_empty() {
                    a.title.clone()
                } else {
                    format!("[{}] {}", cat, a.title)
                };
                ListItem::new(label)
            })
            .collect();
        let daily_list = List::new(daily_items)
            .block(
                Block::default()
                    .title(" 📰 Bandcamp Daily ")
                    .borders(Borders::ALL)
                    .border_style(daily_border_style),
            )
            .highlight_style(Style::default().bg(Color::DarkGray).bold())
            .highlight_symbol("▸ ");
        frame.render_stateful_widget(daily_list, main_chunks[0], &mut self.daily_state);

        // Discover / Search panel
        let discover_border_style = if self.active_panel == Panel::Discover {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        if self.showing_search {
            let items: Vec<ListItem> = self
                .search_results
                .iter()
                .map(|r| {
                    let artist = r.artist.as_deref().unwrap_or("");
                    let label = if artist.is_empty() {
                        r.name.clone()
                    } else {
                        format!("{} — {}", r.name, artist)
                    };
                    ListItem::new(label)
                })
                .collect();
            let title = format!(" 🔎 Search: \"{}\" ", self.search_input);
            let list = List::new(items)
                .block(
                    Block::default()
                        .title(title)
                        .borders(Borders::ALL)
                        .border_style(discover_border_style),
                )
                .highlight_style(Style::default().bg(Color::DarkGray).bold())
                .highlight_symbol("▸ ");
            frame.render_stateful_widget(list, main_chunks[1], &mut self.discover_state);
        } else {
            let items: Vec<ListItem> = self
                .discover_items
                .iter()
                .map(|a| {
                    let label = format!("{} — {}", a.name, a.artist.name);
                    ListItem::new(label)
                })
                .collect();
            let list = List::new(items)
                .block(
                    Block::default()
                        .title(" 🔍 Discover ")
                        .borders(Borders::ALL)
                        .border_style(discover_border_style),
                )
                .highlight_style(Style::default().bg(Color::DarkGray).bold())
                .highlight_symbol("▸ ");
            frame.render_stateful_widget(list, main_chunks[1], &mut self.discover_state);
        }

        // Footer
        let footer_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[2]);

        let search_display = if self.mode == Mode::Search {
            format!(" /{}█", self.search_input)
        } else {
            format!(" {}", self.status_msg)
        };
        let search_style = if self.mode == Mode::Search {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let search_bar = Paragraph::new(search_display)
            .style(search_style)
            .block(Block::default().borders(Borders::TOP));
        frame.render_widget(search_bar, footer_chunks[0]);

        // Now playing
        let np_text = if let Some(ref title) = self.now_playing_title {
            let paused = self
                .player
                .get_now_playing()
                .map(|np| np.paused)
                .unwrap_or(false);
            let icon = if paused { "⏸" } else { "▶" };
            format!(" {} {}", icon, title)
        } else {
            " ▶ Not playing".to_string()
        };
        let np_bar = Paragraph::new(np_text)
            .style(Style::default().fg(Color::Green))
            .block(Block::default().borders(Borders::TOP));
        frame.render_widget(np_bar, footer_chunks[1]);
    }
}

fn restore_terminal() {
    let _ = crossterm::terminal::disable_raw_mode();
    let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);
}

pub async fn run() -> Result<()> {
    // Check we have a real TTY
    use std::io::IsTerminal;
    if !std::io::stdout().is_terminal() {
        anyhow::bail!("TUI requires an interactive terminal. Use a subcommand instead (bc --help).");
    }

    crossterm::terminal::enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;

    // Install panic hook that restores terminal
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        original_hook(info);
    }));

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal).await;

    // Always restore terminal
    restore_terminal();

    result
}

async fn run_app(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>) -> Result<()> {
    let mut app = App::new()?;
    app.load_initial_data().await;

    let mut pending_search: Option<String> = None;

    loop {
        terminal.draw(|f| app.render(f))?;

        // Handle pending play
        if let Some(url) = app.pending_play.take() {
            terminal.draw(|f| app.render(f))?;
            app.play_url(&url).await;
        }

        // Handle pending search
        if let Some(ref query) = pending_search.take() {
            app.status_msg = format!("Searching: {}…", query);
            terminal.draw(|f| app.render(f))?;

            match scrape::search::search(&app.client, query, "all", 1).await {
                Ok(results) => {
                    app.search_results = results.items;
                    app.showing_search = true;
                    app.active_panel = Panel::Discover;
                    if !app.search_results.is_empty() {
                        app.discover_state.select(Some(0));
                    }
                    app.status_msg = format!("Found {} results", app.search_results.len());
                }
                Err(e) => {
                    app.status_msg = format!("Search error: {}", e);
                }
            }
        }

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                let was_search_mode = app.mode == Mode::Search;
                let search_text = app.search_input.clone();
                app.handle_key(key);

                // If we just exited search mode with Enter, trigger search
                if was_search_mode
                    && app.mode == Mode::Normal
                    && key.code == KeyCode::Enter
                    && !search_text.is_empty()
                {
                    pending_search = Some(search_text);
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}
