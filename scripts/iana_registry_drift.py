#!/usr/bin/env python3
"""Compare reviewed IANA special-purpose registry CSV snapshots without network access."""

from __future__ import annotations

import argparse
import csv
import json
import sys
from pathlib import Path

REQUIRED = ("Address Block", "Name", "Destination", "Globally Reachable")
TRACKED = ("Name", "Destination", "Globally Reachable", "Forwardable", "Reserved-by-Protocol")


def load_registry(path: Path) -> dict[str, dict[str, str]]:
    with path.open("r", encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        if reader.fieldnames is None:
            raise ValueError(f"{path}: missing CSV header")
        missing = sorted(set(REQUIRED) - set(reader.fieldnames))
        if missing:
            raise ValueError(f"{path}: missing required columns: {', '.join(missing)}")
        records: dict[str, dict[str, str]] = {}
        for line, row in enumerate(reader, start=2):
            prefix = (row.get("Address Block") or "").strip()
            if not prefix:
                continue
            if prefix in records:
                raise ValueError(f"{path}:{line}: duplicate address block {prefix}")
            records[prefix] = {
                field: " ".join((row.get(field) or "").split())
                for field in TRACKED
                if field in reader.fieldnames
            }
        return records


def compare(baseline: dict[str, dict[str, str]], current: dict[str, dict[str, str]]) -> dict:
    added = [{"prefix": key, "current": current[key]} for key in sorted(current.keys() - baseline.keys())]
    removed = [{"prefix": key, "baseline": baseline[key]} for key in sorted(baseline.keys() - current.keys())]
    changed = [
        {"prefix": key, "baseline": baseline[key], "current": current[key]}
        for key in sorted(baseline.keys() & current.keys())
        if baseline[key] != current[key]
    ]
    return {"added": added, "removed": removed, "changed": changed}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, type=Path, help="Previously reviewed IANA CSV snapshot")
    parser.add_argument("--current", required=True, type=Path, help="Newly downloaded IANA CSV snapshot")
    parser.add_argument("--registry", required=True, choices=("ipv4", "ipv6"))
    args = parser.parse_args()
    try:
        report = compare(load_registry(args.baseline), load_registry(args.current))
    except (OSError, UnicodeError, csv.Error, ValueError) as exc:
        print(f"registry audit failed: {exc}", file=sys.stderr)
        return 2
    report["registry"] = args.registry
    report["review_required"] = bool(report["added"] or report["removed"] or report["changed"])
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
