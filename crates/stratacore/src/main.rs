mod bootstrap;
mod core;
mod domains;
mod http;

use std::{net::SocketAddr, path::PathBuf, sync::Arc};

use anyhow::Context;
use clap::Parser;
use tokio::net::TcpListener;
use tracing::info;

use crate::{
    bootstrap::ensure_fresh_artifacts,
    core::{database::open_primary_store, dispatch::DomainIndex, EngineState},
    domains::finance::FinanceIndex,
    http::router,
};

#[derive(Debug, Parser)]
#[command(name = "stratacore")]
#[command(about = "Local embedded multi-tenant search/database server")]
struct Args {
    #[arg(long, default_value = "data")]
    data_dir: PathBuf,

    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: SocketAddr,

    #[arg(long, default_value = "pipelines/extract_finance.py")]
    finance_pipeline: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();

    ensure_fresh_artifacts(&args.data_dir, &args.finance_pipeline)
        .context("failed to ensure ingestion artifacts")?;

    let db = open_primary_store(&args.data_dir.join("db")).context("failed to open RocksDB")?;
    let finance = FinanceIndex::build(db.clone(), &args.data_dir.join("raw/finance.jsonl"))
        .context("failed to build finance domain")?;

    let state = Arc::new(EngineState {
        domains: vec![DomainIndex::Finance(finance)],
    });

    let app = router(state);
    let listener = TcpListener::bind(args.bind).await?;
    info!(bind = %args.bind, "StrataCore listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
