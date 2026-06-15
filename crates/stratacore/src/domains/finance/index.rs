use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
    sync::Arc,
    time::Instant,
};

use anyhow::{anyhow, Context};
use roaring::RoaringBitmap;
use rocksdb::DB;
use tantivy::{
    collector::TopDocs,
    doc,
    query::QueryParser,
    schema::{TantivyDocument, Value},
    IndexWriter,
};

use super::{FinanceDocument, FinanceScreenerRequest, FinanceScreenerResponse};
use crate::domains::finance::search::FinanceSearch;

const FINANCE_KEY_PREFIX: &str = "FIN_";
const TANTIVY_WRITER_HEAP_BYTES: usize = 16 * 1024 * 1024;
const PE_BUCKET_WIDTH: f64 = 10.0;

#[derive(Clone)]
pub struct FinanceIndex {
    db: Arc<DB>,
    search: FinanceSearch,
    all_rows: RoaringBitmap,
    row_ids: Vec<String>,
    row_by_id: HashMap<String, u32>,
    sectors: HashMap<String, RoaringBitmap>,
    pe_buckets: HashMap<i32, RoaringBitmap>,
    pe_by_row: Vec<Option<f64>>,
}

impl FinanceIndex {
    pub fn build(db: Arc<DB>, jsonl_path: &Path) -> anyhow::Result<Self> {
        if !jsonl_path.exists() {
            return Err(anyhow!(
                "missing finance JSONL at {}; run pipelines/extract_finance.py first",
                jsonl_path.display()
            ));
        }

        let file = File::open(jsonl_path)
            .with_context(|| format!("failed to open {}", jsonl_path.display()))?;
        let reader = BufReader::new(file);
        let search = FinanceSearch::in_memory()?;
        let mut writer = search.index.writer(TANTIVY_WRITER_HEAP_BYTES)?;
        let mut all_rows = RoaringBitmap::new();
        let mut row_ids = Vec::new();
        let mut row_by_id = HashMap::new();
        let mut sectors: HashMap<String, RoaringBitmap> = HashMap::new();
        let mut pe_buckets: HashMap<i32, RoaringBitmap> = HashMap::new();
        let mut pe_by_row = Vec::new();

        for (line_number, line) in reader.lines().enumerate() {
            let line = line.with_context(|| format!("failed to read line {}", line_number + 1))?;
            if line.trim().is_empty() {
                continue;
            }

            let doc: FinanceDocument = serde_json::from_str(&line)
                .with_context(|| format!("invalid finance JSON at line {}", line_number + 1))?;
            let key = finance_key(&doc.id);
            db.put(key.as_bytes(), line.as_bytes())
                .with_context(|| format!("failed to write finance document {}", doc.id))?;

            let row_id = u32::try_from(row_ids.len()).context("too many finance documents")?;
            index_tantivy_document(&search, &mut writer, &doc)?;
            all_rows.insert(row_id);
            row_by_id.insert(doc.id.clone(), row_id);
            row_ids.push(doc.id.clone());
            sectors
                .entry(normalize_filter_value(&doc.sector))
                .or_default()
                .insert(row_id);
            pe_by_row.push(doc.metrics.pe_ratio);
            if let Some(pe_ratio) = doc.metrics.pe_ratio {
                pe_buckets
                    .entry(pe_bucket(pe_ratio))
                    .or_default()
                    .insert(row_id);
            }
        }

        writer.commit()?;

        Ok(Self {
            db,
            search,
            all_rows,
            row_ids,
            row_by_id,
            sectors,
            pe_buckets,
            pe_by_row,
        })
    }

    pub fn get_ticker_json(&self, id: &str) -> anyhow::Result<Option<serde_json::Value>> {
        let key = finance_key(id);
        let Some(bytes) = self.db.get(key.as_bytes())? else {
            return Ok(None);
        };
        let value = serde_json::from_slice(&bytes)
            .with_context(|| format!("stored payload for {id} is not valid JSON"))?;
        Ok(Some(value))
    }

    pub fn screen(
        &self,
        request: &FinanceScreenerRequest,
    ) -> anyhow::Result<FinanceScreenerResponse> {
        let started = Instant::now();
        let mut candidates = self.all_rows.clone();

        if let Some(sector) = request
            .sector
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            let sector_key = normalize_filter_value(sector);
            candidates &= self
                .sectors
                .get(&sector_key)
                .cloned()
                .unwrap_or_else(RoaringBitmap::new);
        }

        if let Some(pe_max) = request.pe_max {
            candidates &= self.pe_max_bitmap(pe_max);
        }

        if let Some(query) = request
            .query
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            candidates &= self.search_bitmap(query)?;
        }

        let limit = request.limit.clamp(1, 100);
        let total_matches = candidates.len() as usize;
        let mut results = Vec::with_capacity(total_matches.min(limit));
        for row_id in candidates.iter().take(limit) {
            if let Some(id) = self.row_ids.get(row_id as usize) {
                if let Some(payload) = self.get_ticker_json(id)? {
                    results.push(payload);
                }
            }
        }

        Ok(FinanceScreenerResponse {
            total_matches,
            elapsed_micros: started.elapsed().as_micros(),
            results,
        })
    }

    fn pe_max_bitmap(&self, pe_max: f64) -> RoaringBitmap {
        let mut matched = RoaringBitmap::new();
        for (bucket, bitmap) in &self.pe_buckets {
            let bucket_start = f64::from(*bucket) * PE_BUCKET_WIDTH;
            if bucket_start <= pe_max {
                matched |= bitmap;
            }
        }

        matched
            .iter()
            .filter(|row_id| {
                self.pe_by_row
                    .get(*row_id as usize)
                    .and_then(|value| *value)
                    .is_some_and(|value| value <= pe_max)
            })
            .collect()
    }

    fn search_bitmap(&self, query: &str) -> anyhow::Result<RoaringBitmap> {
        let reader = self.search.index.reader()?;
        let searcher = reader.searcher();
        let query_parser = QueryParser::for_index(
            &self.search.index,
            vec![self.search.description, self.search.risk_factors],
        );
        let parsed = query_parser.parse_query(query)?;
        let top_docs = searcher.search(&parsed, &TopDocs::with_limit(self.row_ids.len().max(1)))?;
        let mut matched = RoaringBitmap::new();

        for (_score, doc_address) in top_docs {
            let doc: TantivyDocument = searcher.doc(doc_address)?;
            let Some(id) = doc
                .get_first(self.search.id)
                .and_then(|value| value.as_str())
            else {
                continue;
            };
            if let Some(row_id) = self.row_by_id.get(id) {
                matched.insert(*row_id);
            }
        }

        Ok(matched)
    }
}

fn finance_key(id: &str) -> String {
    format!("{FINANCE_KEY_PREFIX}{id}")
}

fn index_tantivy_document(
    search: &FinanceSearch,
    writer: &mut IndexWriter,
    doc: &FinanceDocument,
) -> anyhow::Result<()> {
    writer.add_document(doc!(
        search.id => doc.id.clone(),
        search.description => doc.text_blobs.description.clone(),
        search.risk_factors => doc.text_blobs.risk_factors.clone(),
    ))?;
    Ok(())
}

fn normalize_filter_value(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn pe_bucket(pe_ratio: f64) -> i32 {
    (pe_ratio / PE_BUCKET_WIDTH).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::database::open_primary_store;

    const FIXTURE_JSONL: &str = r#"{"id":"EQ_NVDA","name":"NVIDIA Corporation","sector":"Semiconductors","metrics":{"market_cap":2800000000000,"pe_ratio":75.4,"dividend_yield":0.0002},"text_blobs":{"description":"NVIDIA builds AI accelerators and data center platforms.","risk_factors":"Supply chain constraints and export controls may affect revenue."}}
{"id":"EQ_AAPL","name":"Apple Inc.","sector":"Consumer Electronics","metrics":{"market_cap":3000000000000,"pe_ratio":29.8,"dividend_yield":0.005},"text_blobs":{"description":"Apple designs devices, software, and services.","risk_factors":"Supply chain disruption and regulation may affect operations."}}
{"id":"EQ_INTC","name":"Intel Corporation","sector":"Semiconductors","metrics":{"market_cap":150000000000,"pe_ratio":18.2,"dividend_yield":0.012},"text_blobs":{"description":"Intel manufactures processors and foundry products.","risk_factors":"Supply chain constraints and manufacturing execution may affect margins."}}
"#;

    #[test]
    fn prefixes_keys() {
        assert_eq!(finance_key("EQ_NVDA"), "FIN_EQ_NVDA");
    }

    #[test]
    fn pe_buckets_are_width_ten() {
        assert_eq!(pe_bucket(0.0), 0);
        assert_eq!(pe_bucket(9.9), 0);
        assert_eq!(pe_bucket(10.0), 1);
        assert_eq!(pe_bucket(75.4), 7);
    }

    #[test]
    fn screens_with_text_sector_and_pe_filters() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let jsonl_path = temp.path().join("finance.jsonl");
        std::fs::write(&jsonl_path, FIXTURE_JSONL)?;

        let db = open_primary_store(&temp.path().join("db"))?;
        let index = FinanceIndex::build(db, &jsonl_path)?;
        let response = index.screen(&FinanceScreenerRequest {
            query: Some("supply".to_string()),
            sector: Some("Semiconductors".to_string()),
            pe_max: Some(30.0),
            limit: 10,
        })?;

        assert_eq!(response.total_matches, 1);
        assert_eq!(response.results[0]["id"], "EQ_INTC");
        Ok(())
    }

    #[test]
    fn screener_limit_caps_returned_payloads_not_total() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let jsonl_path = temp.path().join("finance.jsonl");
        std::fs::write(&jsonl_path, FIXTURE_JSONL)?;

        let db = open_primary_store(&temp.path().join("db"))?;
        let index = FinanceIndex::build(db, &jsonl_path)?;
        let response = index.screen(&FinanceScreenerRequest {
            query: Some("supply".to_string()),
            sector: None,
            pe_max: None,
            limit: 1,
        })?;

        assert_eq!(response.total_matches, 3);
        assert_eq!(response.results.len(), 1);
        Ok(())
    }
}
