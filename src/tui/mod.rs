mod app;
mod helpers;
mod keys;
mod playback;
mod queue;
mod theme;
mod ui;

pub async fn run() -> anyhow::Result<()> {
    app::run().await
}
