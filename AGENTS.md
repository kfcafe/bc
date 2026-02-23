# AGENTS.md — bc

Bandcamp terminal client. Browse, discover, and stream music from the command line or a full-screen TUI dashboard.

## Build & test

```sh
cargo build              # debug build
cargo build --release    # release build
cargo install --path .   # install to ~/.cargo/bin/bc
bc --help                # verify CLI
bc                       # launch TUI (needs a real terminal)
```

There are no tests yet. Verify changes compile with `cargo build`.

## Architecture

```
src/
├── main.rs          # Entry: parse CLI, dispatch to command or TUI
├── cli.rs           # clap subcommands + handlers (search, play, album, etc.)
├── client.rs        # BandcampClient: reqwest HTTP client with cookie jar
├── config.rs        # ~/.config/bc/config.toml read/write
├── player.rs        # mpv IPC: play, pause, resume, now-playing over Unix socket
├── types.rs         # All data structs (Album, Track, SearchResult, Article, etc.)
├── scrape/
│   ├── mod.rs       # HTML parsing helpers (select_text, extract_ld_json, etc.)
│   ├── search.rs    # Scrapes bandcamp.com/search HTML
│   ├── album.rs     # Parses album pages (ld+json + data-tralbum)
│   ├── track.rs     # Parses track pages (same pattern as album)
│   ├── artist.rs    # Parses artist/label pages (data-band + music grid)
│   ├── discover.rs  # POSTs to /api/discover/1/discover_web JSON API
│   ├── daily.rs     # Scrapes daily.bandcamp.com article listings
│   ├── fan.rs       # Parses fan collection/wishlist from data-blob
│   ├── download.rs  # Free download handshake (statdownload flow)
│   └── tag.rs       # POSTs to /api/tag_search/2/related_tags
└── tui/
    ├── mod.rs       # Public run() entry point
    ├── app.rs       # App struct, enums (View/HomeTab/InputMode), constructor, data loading, main event loop
    ├── keys.rs      # All handle_*_key() methods + cursor/list helpers
    ├── ui.rs        # All render_*() methods (panels, detail views, overlays)
    ├── playback.rs  # Playback logic: play/pause, queue integration, progress cache, auto-advance
    ├── helpers.rs   # Free functions: move_list_cursor, jump_to_start/end, format_time, centered_rect
    ├── theme.rs     # Color constants + semantic style functions
    └── queue.rs     # Playback queue (push, next, prev, jump, remove)
```

## How Bandcamp scraping works

There is no official API. All data comes from scraping HTML pages and hitting internal JSON endpoints.

**HTML pages** embed structured data in two ways:
- `<script type="application/ld+json">` — basic metadata (name, artist, keywords)
- `<script data-tralbum="...">` — track list with stream URLs (HTML-entity-encoded JSON in an attribute)
- `<script data-blob="...">` — large JSON blob on discover/fan pages

**Stream URLs** are MP3-128 links embedded in `trackinfo[].file["mp3-128"]`. They're time-limited tokens that expire after a few minutes. HQ streams (`mp3-v0`) require an auth cookie.

**JSON APIs** used directly:
- `POST /api/discover/1/discover_web` — discover results (slice: "top", "new", "rec")
- `POST /api/tag_search/2/related_tags` — related tags

## Key patterns

- All scrapers take `&BandcampClient` and return `Result<T>` with types from `types.rs`
- `scrape::mod.rs` has shared helpers: `extract_ld_json()`, `extract_json_attr()`, `select_text()`, `select_attr()`
- The TUI uses a view stack pattern: `view_stack: Vec<View>` tracks navigation (Home → AlbumDetail → etc). `push_view()` drills in, `pop_view()` goes back
- Key handling is dispatched by current view + input mode (Normal, Search, FilterGenre, FilterSort)
- Home view has 5 tabs (Daily, Discover, Collection, Wishlist, Search) switched by Tab or number keys 1-5
- The TUI uses a pending-action pattern: key handlers set `pending_play`, `pending_album_url`, or `pending_artist_url`, which the async event loop processes between frames
- Playback progress is cached (updated every 500ms via IPC) and auto-advances the queue when a track ends
- mpv is controlled via JSON IPC over a Unix socket at `/tmp/bc-mpv.sock`
- mpv runs with `--really-quiet` and null stdio so it doesn't corrupt the TUI

## Common tasks

**Add a new scraper:** Create `src/scrape/foo.rs`, add `pub mod foo;` to `scrape/mod.rs`, use `BandcampClient::get()` or `post_json()`, parse with `scraper::Html` + the helpers in `scrape/mod.rs`, return a type from `types.rs`.

**Add a new CLI command:** Add variant to `Commands` enum in `cli.rs`, add match arm in `run_command()`.

**Add purchasing/download features:** Pricing data comes from `data-tralbum` (`is_purchasable`, `freeDownloadPage`) and `ld+json` (`offers.price`, `offers.priceCurrency`). Free downloads use the statdownload handshake in `scrape/download.rs`. The `open` crate opens URLs in the default browser for paid purchases.

**Add a new TUI keybinding:** Add to the appropriate `handle_*_key()` method in `tui/app.rs` based on which view it applies to. If it needs async work (network), set a `pending_*` field and handle it in the `run_app()` event loop.

**Add a new TUI view:** Add variant to `View` enum, add a `render_*()` method, add a `handle_*_key()` method, wire both into `render()` and `handle_key()` dispatch.

## Dependencies

- `reqwest` (HTTP + cookies), `scraper` (CSS selectors on HTML), `serde_json` (JSON parsing)
- `clap` (CLI), `ratatui` + `crossterm` (TUI)
- `dirs` + `toml` (config), `html-escape` (decode HTML entities), `url` (URL resolution)
- Runtime: `mpv` must be installed for audio playback
