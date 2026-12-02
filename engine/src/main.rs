use clap::Parser;
use reports::core::config::Settings;
use reports::presentation::api::server::run_server;
use reports::presentation::cli::{cli::Commands, Cli};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let cli = Cli::parse();
    let mut settings = Settings::default();
    match cli.command {
        Commands::Serve { port, host } => {
            reports::core::logs::init(&settings, reports::core::logs::sender());
            settings.server_port = port;
            settings.server_host = host;
            run_server(settings).await?;
        }
        Commands::PublishAggregateVisualTemplates => {
            let db = reports::dal::Db::connect(&settings.database_url)?;
            db.check_schema().await?;
            reports::dal::templates::ensure_aggregate_visual_templates(&db).await?;
            db.pool.close().await;
            println!("Aggregate visual template prerequisites are ready.");
        }
        Commands::SyncAggregateSnapshots { project } => {
            reports::core::logs::init(&settings, reports::core::logs::sender());
            let stores = reports::presentation::api::server::production_stores(&settings)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            let state = reports::presentation::api::server::AppState::new(stores, &settings);
            let outcome = state
                .aggregate_sync
                .sync_project(&project)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!("{}", serde_json::to_string(&outcome)?);
            state.stores.db.pool.close().await;
        }
    }
    Ok(())
}
