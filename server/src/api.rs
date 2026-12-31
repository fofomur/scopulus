// SPDX-License-Identifier: GPL-3.0-only

use axum::{Json, Router, routing::get};
use serde::Serialize;

pub fn routes() -> Router {
    Router::new().route("/api/health", get(health))
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

/// Says that the server is running, and nothing else about it.
async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use super::*;

    async fn send_get(path: &str) -> Result<(StatusCode, String), Box<dyn Error>> {
        let request = Request::get(path).body(Body::empty())?;
        let response = routes().oneshot(request).await?;
        let status = response.status();
        let body = to_bytes(response.into_body(), 1024).await?;
        Ok((status, String::from_utf8(body.to_vec())?))
    }

    #[tokio::test]
    async fn health_says_ok() -> Result<(), Box<dyn Error>> {
        let answer = send_get("/api/health").await?;
        assert_eq!(answer, (StatusCode::OK, r#"{"status":"ok"}"#.to_owned()));
        Ok(())
    }

    #[tokio::test]
    async fn unknown_paths_are_not_found() -> Result<(), Box<dyn Error>> {
        let (status, _) = send_get("/api/unknown").await?;
        assert_eq!(status, StatusCode::NOT_FOUND);
        Ok(())
    }
}
