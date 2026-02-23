mod cli;
mod client;
mod config;
mod player;
mod scrape;
mod tui;
mod types;

use clap::Parser;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let parsed = cli::Cli::parse();
    match parsed.command {
        None => tui::run().await?,
        Some(cmd) => cli::run_command(cmd).await?,
    }
    Ok(())
}
