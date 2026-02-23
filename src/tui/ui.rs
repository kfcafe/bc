use std::time::Duration;

use ratatui::prelude::*;
use ratatui::widgets::{
    Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Wrap,
};

use crate::config;

use super::app::{App, HomeTab, InputMode, View};
use super::helpers::{centered_rect, format_time};
use super::theme;

impl App {
    pub(super) fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();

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
        if let Some(ref msg) = self.download_progress {
            let popup = centered_rect(40, 3, area);
            frame.render_widget(Clear, popup);
            let text = Paragraph::new(Line::from(vec![
                Span::styled("  ⟳ ", theme::loading()),
                Span::styled(msg.as_str(), theme::loading()),
            ]))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme::border_active())
                    .style(Style::default().bg(theme::BG_POPUP)),
            );
            frame.render_widget(text, popup);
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
        let queue_info = if self.queue.is_empty() {
            String::new()
        } else {
            format!("  ♫ {} tracks", self.queue.len())
        };
        if !queue_info.is_empty() {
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
            HomeTab::Search => self.render_search_panel(frame, area),
        }
    }

    fn render_daily_panel(&mut self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .daily_articles
            .iter()
            .map(|a| {
                let cat = a.category.as_deref().unwrap_or("");
                let mut spans = Vec::new();
                if !cat.is_empty() {
                    spans.push(Span::styled(format!(" {} ", cat), theme::tag()));
                    spans.push(Span::raw(" "));
                }
                spans.push(Span::styled(&a.title, theme::item_primary()));
                if let Some(ref article_date) = a.date {
                    spans.push(Span::styled(
                        format!("  {}", article_date),
                        theme::item_secondary(),
                    ));
                }
                ListItem::new(Line::from(spans))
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
        let genre_label = self.current_genre_label();
        let sort_label = self.current_sort_label();
        let title = format!(
            " 🔍 Discover — {} / {} [f]ilter [s]ort ",
            genre_label, sort_label
        );

        let now_url = self.now_playing_album_url.clone();
        let items: Vec<ListItem> = self
            .discover_items
            .iter()
            .map(|a| {
                let is_playing = now_url.as_ref().map(|u| u == &a.url).unwrap_or(false);
                let (prefix, name_style) = if is_playing {
                    ("▶ ", theme::now_playing())
                } else {
                    ("", theme::item_primary())
                };
                let line = Line::from(vec![
                    Span::styled(prefix, theme::now_playing()),
                    Span::styled(&a.name, name_style),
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

    fn render_search_panel(&mut self, frame: &mut Frame, area: Rect) {
        if self.search_results.is_empty() {
            let msg = if self.input_mode == InputMode::Search {
                "\n  Type a query and press Enter to search…"
            } else if self.search_input.is_empty() {
                "\n  Press / to search Bandcamp"
            } else {
                "\n  No results found. Press / to search again."
            };
            let paragraph = Paragraph::new(msg)
                .style(theme::item_secondary())
                .block(
                    Block::default()
                        .title(" 🔎 Search ")
                        .title_style(theme::title())
                        .borders(Borders::ALL)
                        .border_style(theme::border_active()),
                );
            frame.render_widget(paragraph, area);
            return;
        }

        let items: Vec<ListItem> = self
            .search_results
            .iter()
            .map(|r| {
                let type_span = match r.result_type.as_str() {
                    "artist" | "label" => Span::styled(
                        format!(" {} ", r.result_type),
                        Style::default().fg(theme::CYAN),
                    ),
                    "album" => Span::styled(
                        format!(" {} ", r.result_type),
                        Style::default().fg(theme::GREEN),
                    ),
                    "track" => Span::styled(
                        format!(" {} ", r.result_type),
                        Style::default().fg(theme::GOLD),
                    ),
                    _ => Span::styled(
                        format!(" {} ", r.result_type),
                        theme::item_secondary(),
                    ),
                };
                let artist = r.artist.as_deref().unwrap_or("");
                let name_part = if artist.is_empty() {
                    Span::styled(&r.name, theme::item_primary())
                } else {
                    Span::styled(
                        format!("{} — {}", r.name, artist),
                        theme::item_primary(),
                    )
                };
                ListItem::new(Line::from(vec![type_span, Span::raw(" "), name_part]))
            })
            .collect();

        let title = format!(
            " 🔎 \"{}\" ({} results) ",
            self.search_input,
            self.search_results.len()
        );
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

        if self.search_results.len() > area.height as usize {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(theme::border_active());
            let mut sb_state = ScrollbarState::new(self.search_results.len())
                .position(self.search_state.selected().unwrap_or(0));
            frame.render_stateful_widget(scrollbar, area, &mut sb_state);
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

        let now_url = self.now_playing_album_url.clone();
        let items: Vec<ListItem> = self
            .collection_items
            .iter()
            .map(|a| {
                let is_playing = now_url.as_ref().map(|u| u == &a.url).unwrap_or(false);
                let (prefix, name_style) = if is_playing {
                    ("▶ ", theme::now_playing())
                } else {
                    ("", theme::item_primary())
                };
                let mut spans = vec![
                    Span::styled(prefix, theme::now_playing()),
                    Span::styled(&a.name, name_style),
                    Span::styled(" — ", theme::item_secondary()),
                    Span::styled(&a.artist.name, theme::item_secondary()),
                ];
                if let Some(ref date) = a.release_date {
                    spans.push(Span::styled(
                        format!("  {}", date),
                        theme::item_secondary(),
                    ));
                }
                ListItem::new(Line::from(spans))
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

        let now_url = self.now_playing_album_url.clone();
        let items: Vec<ListItem> = self
            .wishlist_items
            .iter()
            .map(|a| {
                let is_playing = now_url.as_ref().map(|u| u == &a.url).unwrap_or(false);
                let (prefix, name_style) = if is_playing {
                    ("▶ ", theme::now_playing())
                } else {
                    ("", theme::item_primary())
                };
                let mut spans = vec![
                    Span::styled(prefix, theme::now_playing()),
                    Span::styled(&a.name, name_style),
                    Span::styled(" — ", theme::item_secondary()),
                    Span::styled(&a.artist.name, theme::item_secondary()),
                ];
                if a.is_free {
                    spans.push(Span::styled("  FREE ", theme::price_free()));
                } else if let Some(price) = a.minimum_price {
                    let currency = a.currency.as_deref().unwrap_or("USD");
                    if price == 0.0 {
                        spans.push(Span::styled(
                            "  Name Your Price ",
                            theme::price_nyp(),
                        ));
                    } else {
                        spans.push(Span::styled(
                            format!("  ${:.2} {} ", price, currency),
                            theme::price_paid(),
                        ));
                    }
                }
                ListItem::new(Line::from(spans))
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
        // Price badge
        if album.is_free {
            info_lines.push(Line::from(Span::styled(" FREE ", theme::price_free())));
        } else if let Some(price) = album.minimum_price {
            let currency = album.currency.as_deref().unwrap_or("USD");
            if price == 0.0 {
                info_lines.push(Line::from(Span::styled(
                    " Name Your Price ",
                    theme::price_nyp(),
                )));
            } else {
                info_lines.push(Line::from(Span::styled(
                    format!(" ${:.2} {} ", price, currency),
                    theme::price_paid(),
                )));
            }
        }
        if album.is_purchased == Some(true) {
            info_lines.push(Line::from(Span::styled(
                " ✓ Purchased ",
                theme::price_owned(),
            )));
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
            format!(
                "{} tracks ({} streamable)",
                album.tracks.len(),
                streamable_count
            ),
            theme::item_secondary(),
        )));

        // Keybinding hints
        info_lines.push(Line::from(""));
        let mut hints = vec![
            Span::styled("Enter", theme::help_key()),
            Span::styled(" play  ", theme::help_desc()),
            Span::styled("a", theme::help_key()),
            Span::styled(" queue  ", theme::help_desc()),
        ];
        if album.is_free || album.free_download_url.is_some() {
            hints.push(Span::styled("d", theme::help_key()));
            hints.push(Span::styled(" download  ", theme::help_desc()));
        }
        hints.push(Span::styled("b", theme::help_key()));
        hints.push(Span::styled(" buy", theme::help_desc()));
        info_lines.push(Line::from(hints));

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
        let now_playing = self.now_playing_title.clone();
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

                let is_playing = now_playing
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
        if self.queue.is_empty() {
            let msg = Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  No tracks in queue",
                    theme::item_secondary(),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Press ", theme::item_secondary()),
                    Span::styled("a", theme::help_key()),
                    Span::styled(" on an album to add all its tracks", theme::item_secondary()),
                ]),
                Line::from(vec![
                    Span::styled("  Press ", theme::item_secondary()),
                    Span::styled("Enter", theme::help_key()),
                    Span::styled(" on a track to start playing", theme::item_secondary()),
                ]),
                Line::from(vec![
                    Span::styled("  Press ", theme::item_secondary()),
                    Span::styled("Esc", theme::help_key()),
                    Span::styled(" to go back", theme::item_secondary()),
                ]),
            ])
            .block(
                Block::default()
                    .title(" ♫ Queue ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active()),
            );
            frame.render_widget(msg, area);
            return;
        }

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
        let g_pending = self
            .g_pressed_at
            .map(|t| t.elapsed() < Duration::from_secs(1))
            .unwrap_or(false);

        let line = if self.input_mode == InputMode::Search {
            Line::from(vec![
                Span::styled("  /", theme::search_active()),
                Span::styled(&self.search_input, theme::search_active()),
                Span::styled("█", theme::search_active()),
            ])
        } else if self.loading {
            Line::from(vec![
                Span::styled("  ⟳ ", theme::loading()),
                Span::styled(&self.status_msg, theme::loading()),
            ])
        } else if g_pending {
            Line::from(vec![
                Span::styled("  g", theme::help_key()),
                Span::styled("…  ", theme::item_secondary()),
                Span::styled(&self.status_msg, theme::status()),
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
            (
                "Navigation",
                vec![
                    ("j/k, ↑/↓", "Move up/down"),
                    ("gg", "Jump to top"),
                    ("G", "Jump to bottom"),
                    ("Ctrl+d/u", "Half-page down/up"),
                    ("Tab / Shift+Tab", "Next/prev tab"),
                    ("1-5", "Jump to tab"),
                    ("Enter, l, →", "Open selected"),
                    ("Esc, h, ←", "Go back"),
                ],
            ),
            (
                "Playback",
                vec![
                    ("p", "Play / pause"),
                    ("n", "Next track in queue"),
                    ("N", "Previous track in queue"),
                ],
            ),
            (
                "Queue",
                vec![
                    ("a", "Add to queue"),
                    ("Q", "Open queue view"),
                    ("x", "Remove from queue (in queue view)"),
                    ("c", "Clear queue (in queue view)"),
                ],
            ),
            (
                "Purchase",
                vec![
                    ("d", "Download free album"),
                    ("b", "Open in browser to buy"),
                ],
            ),
            (
                "Discover",
                vec![("f", "Filter by genre"), ("s", "Sort by")],
            ),
            (
                "General",
                vec![("/", "Search (opens Search tab)"), ("?", "Toggle help"), ("q", "Quit")],
            ),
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

        lines.push(Line::from(Span::styled(
            "  j/k to scroll",
            theme::item_secondary(),
        )));

        let content_height = lines.len() as u16;
        let inner_height = popup_area.height.saturating_sub(2); // borders
        let max_scroll = content_height.saturating_sub(inner_height);
        let scroll_offset = self.help_scroll_offset.min(max_scroll);

        let help = Paragraph::new(lines)
            .block(
                Block::default()
                    .title(" Help ")
                    .title_style(theme::title())
                    .borders(Borders::ALL)
                    .border_style(theme::border_active())
                    .style(Style::default().bg(theme::BG_POPUP)),
            )
            .scroll((scroll_offset, 0));
        frame.render_widget(help, popup_area);
    }

    fn render_filter_popup(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        label: &str,
        is_genre: bool,
    ) {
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
                ListItem::new(Span::styled(
                    format!("  {}", g.name),
                    theme::item_primary(),
                ))
            }));
            list
        } else {
            opts.sort_bys
                .iter()
                .map(|s| {
                    ListItem::new(Span::styled(
                        format!("  {}", s.name),
                        theme::item_primary(),
                    ))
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
