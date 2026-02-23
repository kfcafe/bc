# bc — Bandcamp Terminal Client

Browse, discover, and stream Bandcamp music from your terminal.

## Install

```sh
cargo install --path .
```

Requires [mpv](https://mpv.io/) for audio playback.

## Usage

Run `bc` with no arguments to launch the TUI dashboard, or use subcommands:

```sh
bc search "Aphex Twin"           # Search Bandcamp
bc album <url>                   # View album details + tracklist
bc artist <url>                  # View artist info + discography
bc play <url>                    # Stream an album or track via mpv
bc play <url> --track 3          # Stream a specific track
bc discover                      # Browse top releases
bc discover --genre electronic   # Filter by genre
bc discover --options            # List available genres/sorts
bc daily                         # Bandcamp Daily headlines
bc daily --read <url>            # Read an article
bc tag ambient                   # Find related tags
bc auth --set <cookie>           # Set auth cookie for collection access
bc collection                    # Browse purchased music
bc wishlist                      # View wishlist
```

## TUI Dashboard

Launch with `bc` (no args):

- **Tab** — switch between Daily and Discover panels
- **j/k** or **↑/↓** — scroll
- **/** — search mode
- **Enter** — open selected item
- **p** — pause/resume playback
- **q** — quit

## Authentication

For collection/wishlist access, export your `identity` cookie from bandcamp.com:

```sh
bc auth --set "identity=<your-cookie-value>"
```

## Stack

- Rust + tokio async runtime
- reqwest + scraper for HTML scraping
- clap for CLI
- ratatui + crossterm for TUI
- mpv IPC for audio playback
