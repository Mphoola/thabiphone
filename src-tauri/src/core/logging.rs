//! Structured logs: JSON lines in a daily file, kept for seven days.

use std::path::Path;

use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt};

/// Set this variable to change the level, for example `THABIPHONE_LOG=debug`.
const LEVEL_VARIABLE: &str = "THABIPHONE_LOG";

pub fn init(folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(folder)?;
    let file = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("thabiphone")
        .filename_suffix("log")
        .max_log_files(7)
        .build(folder)?;
    let filter = EnvFilter::try_from_env(LEVEL_VARIABLE).unwrap_or_else(|_| EnvFilter::new("info"));
    let console = cfg!(debug_assertions).then(|| fmt::layer().compact().boxed());

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().json().with_writer(file))
        .with(console)
        .try_init()?;
    Ok(())
}
