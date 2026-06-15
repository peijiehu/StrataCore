use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinanceDocument {
    pub id: String,
    pub name: String,
    pub sector: String,
    pub metrics: FinanceMetrics,
    pub text_blobs: FinanceTextBlobs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinanceMetrics {
    pub market_cap: Option<u64>,
    pub pe_ratio: Option<f64>,
    pub dividend_yield: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinanceTextBlobs {
    pub description: String,
    pub risk_factors: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_contract_shape() {
        let raw = r#"{
            "id":"EQ_NVDA",
            "name":"NVIDIA Corporation",
            "sector":"Semiconductors",
            "metrics":{"market_cap":2800000000000,"pe_ratio":75.4,"dividend_yield":0.02},
            "text_blobs":{"description":"NVIDIA invents the GPU.","risk_factors":"Supply chain constraints."}
        }"#;

        let doc: FinanceDocument = serde_json::from_str(raw).expect("valid finance document");
        assert_eq!(doc.id, "EQ_NVDA");
        assert_eq!(doc.metrics.pe_ratio, Some(75.4));
    }
}
