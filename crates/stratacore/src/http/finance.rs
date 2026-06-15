use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;

use crate::{core::EngineState, domains::finance::FinanceScreenerRequest};

pub fn router() -> Router<Arc<EngineState>> {
    Router::new()
        .route("/ticker/{id}", get(get_ticker))
        .route("/screener", post(screen))
}

async fn get_ticker(State(state): State<Arc<EngineState>>, Path(id): Path<String>) -> Response {
    let Some(finance) = state.finance() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":"finance domain is not mounted"})),
        )
            .into_response();
    };

    match finance.get_ticker_json(&id) {
        Ok(Some(payload)) => Json(payload).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({"error":"ticker not found","id":id})),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":err.to_string()})),
        )
            .into_response(),
    }
}

async fn screen(
    State(state): State<Arc<EngineState>>,
    Json(request): Json<FinanceScreenerRequest>,
) -> Response {
    let Some(finance) = state.finance() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":"finance domain is not mounted"})),
        )
            .into_response();
    };

    match finance.screen(&request) {
        Ok(response) => Json(response).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":err.to_string()})),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    use crate::{
        core::{database::open_primary_store, dispatch::DomainIndex},
        domains::finance::FinanceIndex,
        http::router as app_router,
    };

    const FIXTURE_JSONL: &str = r#"{"id":"EQ_NVDA","name":"NVIDIA Corporation","sector":"Semiconductors","metrics":{"market_cap":2800000000000,"pe_ratio":75.4,"dividend_yield":0.0002},"text_blobs":{"description":"NVIDIA builds AI accelerators and data center platforms.","risk_factors":"Supply chain constraints and export controls may affect revenue."}}
{"id":"EQ_INTC","name":"Intel Corporation","sector":"Semiconductors","metrics":{"market_cap":150000000000,"pe_ratio":18.2,"dividend_yield":0.012},"text_blobs":{"description":"Intel manufactures processors and foundry products.","risk_factors":"Supply chain constraints and manufacturing execution may affect margins."}}
"#;

    #[tokio::test]
    async fn posts_finance_screener_request() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let jsonl_path = temp.path().join("finance.jsonl");
        std::fs::write(&jsonl_path, FIXTURE_JSONL)?;

        let db = open_primary_store(&temp.path().join("db"))?;
        let finance = FinanceIndex::build(db, &jsonl_path)?;
        let state = Arc::new(EngineState {
            domains: vec![DomainIndex::Finance(finance)],
        });
        let app = app_router(state);

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/finance/screener")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"query":"supply","sector":"Semiconductors","pe_max":30,"limit":5}"#,
                    ))?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 1024 * 1024).await?;
        let payload: serde_json::Value = serde_json::from_slice(&body)?;
        assert_eq!(payload["total_matches"], 1);
        assert_eq!(payload["results"][0]["id"], "EQ_INTC");
        Ok(())
    }
}
