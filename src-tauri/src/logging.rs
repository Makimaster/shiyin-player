use std::{io, path::PathBuf};

use tauri::{AppHandle, Manager};
use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::error::AppError;

pub(crate) fn init(app: &AppHandle) -> Result<(PathBuf, WorkerGuard), AppError> {
    let open = |dir: PathBuf| -> Result<_, AppError> {
        std::fs::create_dir_all(&dir)?;
        let appender = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix("shiyin.log")
            .build(&dir)
            .map_err(|error| AppError::Internal(format!("cannot open log file: {error}")))?;
        Ok((dir, appender))
    };
    let primary = app
        .path()
        .app_log_dir()
        .map_err(|error| AppError::Internal(format!("cannot resolve app log directory: {error}")))
        .and_then(open);
    let (log_dir, appender, fallback_reason) = match primary {
        Ok((dir, appender)) => (dir, appender, None),
        Err(primary_error) => {
            let fallback = app
                .path()
                .home_dir()
                .map_err(|error| {
                    AppError::Internal(format!("cannot resolve home directory: {error}"))
                })?
                .join(".shiyin")
                .join("logs");
            let (dir, appender) = open(fallback).map_err(|fallback_error| {
                AppError::Internal(format!(
                    "{primary_error}; fallback log directory: {fallback_error}"
                ))
            })?;
            (dir, appender, Some(primary_error))
        }
    };

    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer().with_writer(io::stderr))
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false),
        )
        .try_init()
        .map_err(|error| AppError::Internal(format!("cannot initialize tracing: {error}")))?;
    if let Some(error) = fallback_reason {
        tracing::warn!(%error, path = %log_dir.display(), "using fallback log directory");
    }

    Ok((log_dir, guard))
}
