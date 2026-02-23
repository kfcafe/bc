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
bc download <url>                # Download a free/name-your-price album
bc download <url> -f flac        # Download in FLAC format
bc download <url> -o ~/Downloads # Download to specific directory
bc tag ambient                   # Find related tags
bc auth --set <cookie>           # Set auth cookie for collection access
bc collection                    # Browse purchased music
bc wishlist                      # View wishlist
```

## TUI Dashboard

Launch with `bc` (no args). Full-featured Bandcamp browser with four tabs, drill-down views, a playback queue, and a live progress bar.

### Tabs

| Key | Tab | Description |
|-----|-----|-------------|
| `1` | 📰 Daily | Bandcamp Daily articles |
| `2` | 🔍 Discover | Browse by genre & sort, filter in-app |
| `3` | 📦 Collection | Your purchased music (requires auth) |
| `4` | 💜 Wishlist | Your wishlist (requires auth) |

Switch tabs with **Tab** / **Shift+Tab** or press **1–4** directly.

### Navigation (Vim-style)

| Key | Action |
|-----|--------|
| `j` / `k` or `↑` / `↓` | Move up / down |
| `gg` | Jump to top |
| `G` | Jump to bottom |
| `Ctrl+d` / `Ctrl+u` | Half-page down / up |
| `Enter`, `l`, `→` | Open selected item |
| `Esc`, `h`, `←` | Go back |

### Playback & Queue

| Key | Action |
|-----|--------|
| `p` | Play / pause |
| `n` | Next track in queue |
| `N` | Previous track in queue |
| `a` | Add selected to queue |
| `Q` | Open queue view |
| `d` | Remove track (in queue view) |
| `c` | Clear queue (in queue view) |

The now-playing bar shows track name, elapsed/total time, and a live progress bar. Tracks auto-advance through the queue.

### Purchasing & Downloads

In the **Album Detail** view:

| Key | Action |
|-----|--------|
| `d` | Download free/name-your-price album (saved to `~/Music/bc/`) |
| `b` | Open album in browser to purchase |

Albums show a pricing badge: **FREE**, **Name Your Price**, or the price (e.g. **$7.00 USD**). Purchased albums show a **✓ Purchased** indicator.

For paid albums, `b` opens the URL in your default browser so you can complete the purchase with your payment method. After buying, refresh your Collection tab to see the new album.

### Discover Filtering

While on the Discover tab:

| Key | Action |
|-----|--------|
| `f` | Open genre filter popup |
| `s` | Open sort popup |

Select a genre/sort and press Enter to reload results.

### Other

| Key | Action |
|-----|--------|
| `/` | Search Bandcamp |
| `?` | Show help overlay |
| `q` | Quit |

### Views

- **Album Detail** — Opens when you select an album. Shows album info, tags, description on the left; tracklist on the right. Play individual tracks with Enter, queue the whole album with `a`.
- **Artist Detail** — Opens when you select an artist/label from search. Shows bio and location on the left; discography on the right. Select a release and press Enter to open it.
- **Queue** — Full-screen queue view. See all queued tracks, jump to any track with Enter, remove with `d`, clear with `c`.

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
