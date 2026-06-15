use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, SystemTime},
};

use anyhow::{anyhow, Context};
use tracing::info;

const MAX_ARTIFACT_AGE: Duration = Duration::from_secs(24 * 60 * 60);

pub fn ensure_fresh_artifacts(data_dir: &Path, finance_pipeline: &Path) -> anyhow::Result<()> {
    let finance_jsonl = data_dir.join("raw/finance.jsonl");
    if artifact_is_fresh(&finance_jsonl)? {
        return Ok(());
    }

    info!(
        artifact = %finance_jsonl.display(),
        "finance artifact is missing or stale; running ingestion"
    );

    let status = Command::new("python3")
        .arg(finance_pipeline)
        .arg("--output")
        .arg(&finance_jsonl)
        .status()
        .with_context(|| format!("failed to launch {}", finance_pipeline.display()))?;

    if !status.success() {
        return Err(anyhow!(
            "finance ingestion failed with exit status {}",
            status
        ));
    }

    Ok(())
}

fn artifact_is_fresh(path: &Path) -> anyhow::Result<bool> {
    let Ok(metadata) = fs::metadata(path) else {
        return Ok(false);
    };
    let modified = metadata.modified()?;
    let age = SystemTime::now()
        .duration_since(modified)
        .unwrap_or(Duration::ZERO);
    Ok(age <= MAX_ARTIFACT_AGE)
}
