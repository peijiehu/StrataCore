mod demo;
mod finance;

use std::sync::Arc;

use axum::Router;
use tower_http::trace::TraceLayer;

use crate::core::EngineState;

pub fn router(state: Arc<EngineState>) -> Router {
    demo::router()
        .nest("/api/finance", finance::router())
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}
