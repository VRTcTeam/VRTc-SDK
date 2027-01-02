#!/usr/bin/env python3
"""Compare reviewed IANA special-purpose registry CSV snapshots without network access."""

from __future__ import annotations

import argparse
import csv
import hashlib
import ipaddress
import io
import json
import re
import sys
from pathlib import Path

TRACKED = (
    "Name",
    "Destination",
    "Globally Reachable",
    "Forwardable",
    "Reserved-by-Protocol",
)
REQUIRED = ("Address Block", *TRACKED)
IP_VERSIONS = {"ipv4": 4, "ipv6": 6}
MAX_SAFE_INTEGER = 9_007_199_254_740_991


def _reject_duplicate_json_members(pairs):
    """Build a JSON object while rejecting ambiguous duplicate member names."""
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON object member: {key}")
        result[key] = value
    return result


def load_registry_snapshot(
    path: Path, registry: str | None = None
) -> tuple[dict[str, dict[str, str]], dict[str, int | str]]:
    """Parse and fingerprint one immutable byte snapshot in a single read."""
    if registry is not None and registry not in IP_VERSIONS:
        raise ValueError(f"unsupported registry family: {registry}")

    content = path.read_bytes()
    metadata = {"sha256": hashlib.sha256(content).hexdigest(), "size_bytes": len(content)}
    text = content.decode("utf-8-sig")
    with io.StringIO(text, newline="") as stream:
        reader = csv.DictReader(stream, strict=True)
        if reader.fieldnames is None:
            raise ValueError(f"{path}: missing CSV header")
        if len(reader.fieldnames) != len(set(reader.fieldnames)):
            raise ValueError(f"{path}: duplicate CSV column names")
        missing = sorted(set(REQUIRED) - set(reader.fieldnames))
        if missing:
            raise ValueError(f"{path}: missing required columns: {', '.join(missing)}")

        records: dict[str, dict[str, str]] = {}
        expected_version = IP_VERSIONS[registry] if registry is not None else None
        for row in reader:
            line = reader.line_num
            if None in row:
                raise ValueError(f"{path}:{line}: row has more fields than the CSV header")
            missing_values = [field for field in REQUIRED if row.get(field) is None]
            if missing_values:
                raise ValueError(
                    f"{path}:{line}: row is missing values for: {', '.join(missing_values)}"
                )

            raw_prefix = row["Address Block"].strip()
            if not raw_prefix:
                raise ValueError(f"{path}:{line}: non-empty row has no Address Block")
            try:
                network = ipaddress.ip_network(raw_prefix, strict=True)
            except ValueError as exc:
                raise ValueError(f"{path}:{line}: invalid address block {raw_prefix!r}") from exc
            if expected_version is not None and network.version != expected_version:
                raise ValueError(
                    f"{path}:{line}: {raw_prefix!r} is IPv{network.version}, "
                    f"not an {registry.upper()} registry entry"
                )

            prefix = str(network)
            if prefix in records:
                raise ValueError(f"{path}:{line}: duplicate address block {prefix}")
            records[prefix] = {field: " ".join(row[field].split()) for field in TRACKED}
        if not records:
            raise ValueError(f"{path}: registry snapshot contains no address blocks")
        return records, metadata



def verify_snapshot_manifest(
    metadata: dict[str, int | str], manifest_path: Path, registry: str
) -> None:
    """Verify a snapshot's exact-byte metadata against a local versioned manifest."""
    try:
        manifest = json.loads(
            manifest_path.read_text(encoding="utf-8"),
            object_pairs_hook=_reject_duplicate_json_members,
        )
    except (OSError, UnicodeError, json.JSONDecodeError, ValueError) as exc:
        raise ValueError(f"{manifest_path}: unable to read valid manifest: {exc}") from exc

    required = {"schema_version", "registry", "sha256", "size_bytes"}
    if not isinstance(manifest, dict) or set(manifest) != required:
        raise ValueError(f"{manifest_path}: manifest must contain exactly {', '.join(sorted(required))}")
    if type(manifest["schema_version"]) is not int or manifest["schema_version"] != 1:
        raise ValueError(f"{manifest_path}: unsupported manifest schema_version")
    if not isinstance(manifest["registry"], str) or manifest["registry"] not in IP_VERSIONS or manifest["registry"] != registry:
        raise ValueError(f"{manifest_path}: registry family does not match {registry}")
    digest = manifest["sha256"]
    if not isinstance(digest, str) or re.fullmatch(r"[0-9a-f]{64}", digest) is None:
        raise ValueError(f"{manifest_path}: sha256 must be 64 lowercase hexadecimal characters")
    size = manifest["size_bytes"]
    if type(size) is not int or size < 0:
        raise ValueError(f"{manifest_path}: size_bytes must be a non-negative integer")
    if size > MAX_SAFE_INTEGER:
        raise ValueError(f"{manifest_path}: size_bytes exceeds the version 1 cross-language safe integer limit")
    if digest != metadata["sha256"] or size != metadata["size_bytes"]:
        raise ValueError(f"{manifest_path}: snapshot fingerprint or byte length does not match")




def write_snapshot_manifest(
    metadata: dict[str, int | str], manifest_path: Path, registry: str
) -> None:
    """Create a deterministic UTF-8 manifest without overwriting an existing file."""
    if registry not in IP_VERSIONS:
        raise ValueError(f"unsupported registry family: {registry}")
    digest = metadata.get("sha256")
    size = metadata.get("size_bytes")
    if not isinstance(digest, str) or re.fullmatch(r"[0-9a-f]{64}", digest) is None:
        raise ValueError("metadata sha256 must be 64 lowercase hexadecimal characters")
    if type(size) is not int or size < 0:
        raise ValueError("metadata size_bytes must be a non-negative integer")
    if size > MAX_SAFE_INTEGER:
        raise ValueError("metadata size_bytes exceeds the version 1 cross-language safe integer limit")

    manifest = {
        "schema_version": 1,
        "registry": registry,
        "sha256": digest,
        "size_bytes": size,
    }
    serialized = json.dumps(manifest, sort_keys=True, separators=(",", ":"), ensure_ascii=True) + "\n"
    try:
        with manifest_path.open("x", encoding="utf-8", newline="") as stream:
            stream.write(serialized)
    except FileExistsError as exc:
        raise ValueError(f"{manifest_path}: refusing to overwrite existing manifest") from exc
    except OSError:
        manifest_path.unlink(missing_ok=True)
        raise


def load_registry(path: Path, registry: str | None = None) -> dict[str, dict[str, str]]:
    """Compatibility helper returning parsed records without exposing metadata."""
    return load_registry_snapshot(path, registry)[0]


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
    parser.add_argument("--current", required=True, type=Path, help="Newly obtained IANA CSV snapshot")
    parser.add_argument("--registry", required=True, choices=("ipv4", "ipv6"))
    parser.add_argument("--baseline-manifest", type=Path, help="Optional local manifest for the baseline snapshot")
    parser.add_argument("--current-manifest", type=Path, help="Optional local manifest for the current snapshot")
    parser.add_argument("--write-baseline-manifest", type=Path, help="Create a new manifest for the baseline snapshot; refuses overwrite")
    parser.add_argument("--write-current-manifest", type=Path, help="Create a new manifest for the current snapshot; refuses overwrite")
    args = parser.parse_args()
    try:
        baseline_records, baseline_metadata = load_registry_snapshot(args.baseline, args.registry)
        current_records, current_metadata = load_registry_snapshot(args.current, args.registry)
        if args.baseline_manifest is not None:
            verify_snapshot_manifest(baseline_metadata, args.baseline_manifest, args.registry)
        if args.current_manifest is not None:
            verify_snapshot_manifest(current_metadata, args.current_manifest, args.registry)
        output_paths = [
            path.resolve()
            for path in (args.write_baseline_manifest, args.write_current_manifest)
            if path is not None
        ]
        if len(output_paths) != len(set(output_paths)):
            raise ValueError("baseline and current manifest output paths must be different")
        input_paths = [
            path.resolve()
            for path in (
                args.baseline, args.current, args.baseline_manifest, args.current_manifest
            )
            if path is not None
        ]
        if set(output_paths) & set(input_paths):
            raise ValueError("manifest output path must not overwrite an input file")
        if any(path.exists() for path in output_paths):
            raise ValueError("manifest output path already exists")
        if any(not path.parent.is_dir() for path in output_paths):
            raise ValueError("manifest output parent directory must already exist")
        if args.write_baseline_manifest is not None:
            write_snapshot_manifest(baseline_metadata, args.write_baseline_manifest, args.registry)
        if args.write_current_manifest is not None:
            write_snapshot_manifest(current_metadata, args.write_current_manifest, args.registry)
        report = compare(baseline_records, current_records)
        report["snapshots"] = {
            "baseline": baseline_metadata,
            "current": current_metadata,
        }
    except (OSError, UnicodeError, csv.Error, ValueError) as exc:
        print(f"registry audit failed: {exc}", file=sys.stderr)
        return 2
    report["registry"] = args.registry
    report["review_required"] = bool(report["added"] or report["removed"] or report["changed"])
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
