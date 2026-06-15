#!/usr/bin/env python3
"""Validate that a file contains independent JSON objects per line."""

from __future__ import annotations

import json
import sys
from pathlib import Path


REQUIRED_TOP_LEVEL = {"id", "name", "sector", "metrics", "text_blobs"}
REQUIRED_METRICS = {"market_cap", "pe_ratio", "dividend_yield"}
REQUIRED_TEXT_BLOBS = {"description", "risk_factors"}


def validate(path: Path) -> int:
    count = 0
    with path.open("r", encoding="utf-8") as handle:
        for line_number, line in enumerate(handle, start=1):
            stripped = line.strip()
            if not stripped:
                raise ValueError(f"line {line_number}: blank lines are not valid JSONL records")
            record = json.loads(stripped)
            if not isinstance(record, dict):
                raise ValueError(f"line {line_number}: record must be a JSON object")
            missing = REQUIRED_TOP_LEVEL - set(record)
            if missing:
                raise ValueError(f"line {line_number}: missing keys {sorted(missing)}")
            if not isinstance(record["metrics"], dict):
                raise ValueError(f"line {line_number}: metrics must be an object")
            if not isinstance(record["text_blobs"], dict):
                raise ValueError(f"line {line_number}: text_blobs must be an object")
            metric_missing = REQUIRED_METRICS - set(record["metrics"])
            if metric_missing:
                raise ValueError(f"line {line_number}: missing metrics keys {sorted(metric_missing)}")
            text_missing = REQUIRED_TEXT_BLOBS - set(record["text_blobs"])
            if text_missing:
                raise ValueError(f"line {line_number}: missing text_blobs keys {sorted(text_missing)}")
            count += 1
    return count


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: validate_jsonl.py <path>")
    path = Path(sys.argv[1])
    count = validate(path)
    print(f"valid jsonl: {count} records")


if __name__ == "__main__":
    main()
