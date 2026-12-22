use std::process::ExitCode;

use relmo_server::{Settings, app, check_health};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let argument = std::env::args().nth(1);
    let result = match argument.as_deref() {
        None => run().await,
        Some("healthcheck") => settings().and_then(|settings| check_health(settings.listen)),
        Some(other) => Err(format!(
            "\"{other}\" is not a command, only \"healthcheck\""
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn settings() -> Result<Settings, String> {
    Settings::from_env(|name| std::env::var(name).ok())
}

async fn run() -> Result<(), String> {
    let settings = settings()?;
    let address = settings.listen;
    tracing::info!(
        variant = ?settings.variant,
        base_path = settings.base_path.as_ref().map_or("from proxy", |path| path.as_str()),
        maps = settings.maps_api_key.is_some(),
        "starting RELMO"
    );
    let app = app(settings)?;
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| format!("cannot listen on {address}: {error}"))?;
    tracing::info!("listening on http://{address}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await
        .map_err(|error| error.to_string())
}

/// Resolves on Ctrl+C and, on Unix, on the signal that `docker stop` sends.
async fn shutdown() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}
