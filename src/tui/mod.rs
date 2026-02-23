pub mod app;
mod queue;
mod theme;

pub async fn run() -> anyhow::Result<()> {
    app::run().await
}
