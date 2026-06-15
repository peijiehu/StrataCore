use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct FinanceScreenerRequest {
    pub query: Option<String>,
    pub sector: Option<String>,
    pub pe_max: Option<f64>,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinanceScreenerResponse {
    pub total_matches: usize,
    pub elapsed_micros: u128,
    pub results: Vec<serde_json::Value>,
}

fn default_limit() -> usize {
    20
}
