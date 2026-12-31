// SPDX-License-Identifier: GPL-3.0-only

mod api;
mod config;

use std::error::Error;
use std::process::ExitCode;

use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Scopulus stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let address = config::listen_address(std::env::var("SCOPULUS_LISTEN").ok().as_deref())?;
    let listener = TcpListener::bind(address).await?;
    println!("Scopulus is listening on http://{}", listener.local_addr()?);

    axum::serve(listener, api::routes())
        .with_graceful_shutdown(stop_requested())
        .await?;
    Ok(())
}

/// Ends when Docker (or a person pressing Ctrl+C) asks the server to stop.
async fn stop_requested() {
    use tokio::signal::unix::{SignalKind, signal};

    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        return;
    };
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
