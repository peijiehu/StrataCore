use std::sync::Arc;

use axum::{response::Html, routing::get, Router};

use crate::core::EngineState;

pub fn router() -> Router<Arc<EngineState>> {
    Router::new().route("/", get(demo))
}

async fn demo() -> Html<&'static str> {
    Html(include_str!("demo.html"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    use crate::core::EngineState;

    #[tokio::test]
    async fn serves_demo_page() -> anyhow::Result<()> {
        let state = Arc::new(EngineState {
            domains: Vec::new(),
        });
        let response = router()
            .with_state(state)
            .oneshot(Request::builder().uri("/").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 1024 * 1024).await?;
        let html = std::str::from_utf8(&body)?;
        assert!(html.contains("StrataCore"));
        assert!(html.contains("Finance Screener"));
        Ok(())
    }
}
