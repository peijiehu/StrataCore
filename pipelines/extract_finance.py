#!/usr/bin/env python3
"""Extract Finance-domain documents into StrataCore's JSONL contract."""

from __future__ import annotations

import argparse
import json
import math
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Iterable


@dataclass(frozen=True)
class FinanceMetrics:
    market_cap: int | None
    pe_ratio: float | None
    dividend_yield: float | None


@dataclass(frozen=True)
class FinanceTextBlobs:
    description: str
    risk_factors: str


@dataclass(frozen=True)
class FinanceDocument:
    id: str
    name: str
    sector: str
    metrics: FinanceMetrics
    text_blobs: FinanceTextBlobs


OFFLINE_SAMPLE = [
    FinanceDocument(
        id="EQ_NVDA",
        name="NVIDIA Corporation",
        sector="Semiconductors",
        metrics=FinanceMetrics(
            market_cap=2_800_000_000_000,
            pe_ratio=75.4,
            dividend_yield=0.0002,
        ),
        text_blobs=FinanceTextBlobs(
            description=(
                "NVIDIA designs accelerated computing platforms, graphics "
                "processors, and AI infrastructure for data centers, gaming, "
                "automotive systems, and professional visualization."
            ),
            risk_factors=(
                "NVIDIA faces supply chain constraints, export controls, "
                "customer concentration, and rapid product-cycle competition."
            ),
        ),
    ),
    FinanceDocument(
        id="EQ_AAPL",
        name="Apple Inc.",
        sector="Consumer Electronics",
        metrics=FinanceMetrics(
            market_cap=3_000_000_000_000,
            pe_ratio=29.8,
            dividend_yield=0.005,
        ),
        text_blobs=FinanceTextBlobs(
            description=(
                "Apple designs smartphones, personal computers, tablets, "
                "wearables, accessories, and digital services."
            ),
            risk_factors=(
                "Apple faces platform regulation, supply chain disruption, "
                "foreign exchange exposure, and intense device competition."
            ),
        ),
    ),
]


def _normalize_ticker(raw: str) -> str:
    return raw.strip().upper().replace("-", ".")


def _doc_id(ticker: str) -> str:
    return f"EQ_{ticker.replace('.', '_')}"


def _safe_str(value: Any, fallback: str = "") -> str:
    if value is None:
        return fallback
    text = str(value).strip()
    return text if text else fallback


def _safe_int(value: Any) -> int | None:
    if value is None:
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


def _safe_float(value: Any) -> float | None:
    if value is None:
        return None
    try:
        parsed = float(value)
    except (TypeError, ValueError):
        return None
    return parsed if math.isfinite(parsed) else None


def fetch_documents(tickers: Iterable[str]) -> list[FinanceDocument]:
    try:
        import yfinance as yf
    except ImportError as exc:
        raise SystemExit(
            "yfinance is not installed. Run `pip install -r requirements.txt`, "
            "or use `--offline-sample`."
        ) from exc

    docs: list[FinanceDocument] = []
    for raw_ticker in tickers:
        ticker = _normalize_ticker(raw_ticker)
        if not ticker:
            continue

        info = yf.Ticker(ticker).get_info()
        name = _safe_str(info.get("longName"), fallback=ticker)
        sector = _safe_str(info.get("sector"), fallback="Unknown")
        description = _safe_str(info.get("longBusinessSummary"))
        risk_factors = _safe_str(
            info.get("riskFactors"),
            fallback="Risk factor disclosures are unavailable from this source.",
        )

        docs.append(
            FinanceDocument(
                id=_doc_id(ticker),
                name=name,
                sector=sector,
                metrics=FinanceMetrics(
                    market_cap=_safe_int(info.get("marketCap")),
                    pe_ratio=_safe_float(info.get("trailingPE")),
                    dividend_yield=_safe_float(info.get("dividendYield")),
                ),
                text_blobs=FinanceTextBlobs(
                    description=description,
                    risk_factors=risk_factors,
                ),
            )
        )
    return docs


def write_jsonl(docs: Iterable[FinanceDocument], output: Path) -> int:
    output.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    with output.open("w", encoding="utf-8") as handle:
        for doc in docs:
            handle.write(json.dumps(asdict(doc), separators=(",", ":"), allow_nan=False))
            handle.write("\n")
            count += 1
    return count


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--tickers",
        nargs="+",
        default=["NVDA", "AAPL", "MSFT", "GOOGL", "AMZN"],
        help="Equity ticker universe to extract.",
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=Path("data/raw/finance.jsonl"),
        help="Destination JSON Lines file.",
    )
    parser.add_argument(
        "--offline-sample",
        action="store_true",
        help="Write deterministic sample records without yfinance or network access.",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    docs = OFFLINE_SAMPLE if args.offline_sample else fetch_documents(args.tickers)
    count = write_jsonl(docs, args.output)
    print(f"wrote {count} finance documents to {args.output}")


if __name__ == "__main__":
    main()
