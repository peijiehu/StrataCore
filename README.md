# StrataCore

StrataCore is an embeddable, local-first search/database server built around
strict domain contracts and static enum dispatch.

This repository currently implements the initial Finance-domain scaffold:

- Python ingestion to `data/raw/finance.jsonl`
- Rust workspace layout for the Axum server
- typed `FinanceDocument` contract
- static `DomainIndex` dispatch
- laptop-constrained RocksDB configuration
- builder logic for `FIN_`-prefixed records
- browser demo served at `/`
- `GET /api/finance/ticker/{id}`
- `POST /api/finance/screener` with Tantivy text search and Roaring filters

## Current Status

Phase 1 and the first Phase 3 slice are implemented for the Finance domain.
The server can ingest finance JSONL into RocksDB, build an in-memory Tantivy
text index, build Roaring bitmap filters, fetch individual ticker payloads, and
screen records by text, sector, and maximum P/E.

Verified locally:

```sh
cargo fmt --check
cargo check
cargo test
python3 pipelines/validate_jsonl.py data/raw/finance.jsonl
```

Live data extraction still depends on `yfinance` and network access. Contract
validation is available without network access via the offline sample mode.

## Python Ingestion

Create a virtual environment and install dependencies:

```sh
python3 -m venv .venv
. .venv/bin/activate
pip install -r requirements.txt
```

Fetch live finance data:

```sh
python pipelines/extract_finance.py --tickers NVDA AAPL MSFT --output data/raw/finance.jsonl
```

Generate deterministic sample data without network or `yfinance`:

```sh
python pipelines/extract_finance.py --offline-sample --output data/raw/finance.jsonl
python pipelines/validate_jsonl.py data/raw/finance.jsonl
```

## Rust Server

Run the local server:

```sh
cargo run -p stratacore -- --data-dir data --bind 127.0.0.1:8080
```

Open the browser demo:

```text
http://127.0.0.1:8080/
```

Fetch a ticker payload:

```sh
curl http://127.0.0.1:8080/api/finance/ticker/EQ_NVDA
```

Screen finance documents by full-text query, sector, and maximum P/E:

```sh
curl -X POST http://127.0.0.1:8080/api/finance/screener \
  -H 'content-type: application/json' \
  -d '{"query":"supply","sector":"Consumer Electronics","pe_max":30,"limit":5}'
```

Screener request fields:

```json
{
  "query": "supply",
  "sector": "Consumer Electronics",
  "pe_max": 30,
  "limit": 5
}
```

All fields are optional. `limit` defaults to `20` and is capped at `100`.

On some macOS Command Line Tools installs, RocksDB's native C++ build needs the
SDK's libc++ include path explicitly. This repo sets that in
`.cargo/config.toml`; if you run Cargo from outside the repo, use:

```sh
CXXFLAGS='-isysroot /Library/Developer/CommandLineTools/SDKs/MacOSX.sdk -I /Library/Developer/CommandLineTools/SDKs/MacOSX.sdk/usr/include/c++/v1' \
  cargo test
```

## Layout

```text
pipelines/
  extract_finance.py      Finance JSONL extractor
  validate_jsonl.py       JSON Lines validation helper
crates/stratacore/
  src/bootstrap/          startup artifact checks and ingestion command
  src/core/               RocksDB and domain dispatch
  src/domains/finance/    Finance contract, Tantivy search, and bitmap filters
  src/http/               Axum routes and embedded browser demo
data/raw/                 ingestion outputs
data/db/                  local RocksDB files, ignored by git
```

## Next Work

- Persist Tantivy and bitmap artifacts to disk instead of rebuilding them on
  every startup.
- Add richer screener predicates, such as minimum P/E and market-cap ranges.
- Add Phase 4 historical price ingestion, range scans, moving averages, and
  live polling.
