# M42 — Registry Snapshot Provenance & Reproducibility

## Status

Implemented; snapshot parsing and provenance use the same single-read API.

## Purpose

Make offline IANA registry drift reports traceable to the exact input bytes without introducing network access, clock-dependent output, or automatic security-policy changes.

## Requirements

- Read each snapshot once, then parse and compute SHA-256 from that same in-memory byte sequence so the report fingerprint cannot describe different bytes from those used for the comparison.
- Compute SHA-256 over the exact bytes of each baseline and current CSV snapshot.
- Include each snapshot's byte length and SHA-256 digest in the JSON report.
- Keep the digest independent of CSV parsing and whitespace normalization; it identifies the original file, not its normalized records.
- Generate identical metadata and report output for identical input bytes.
- Fail through the existing CLI error path if either snapshot cannot be read.
- Keep registry acquisition outside this tool. No network access or runtime Fetcher integration is permitted.
- Provenance metadata is informational and does not approve registry changes or modify the Rust address classifier.

## Report shape

The report adds a `snapshots` object:

```json
{
  "snapshots": {
    "baseline": {"sha256": "<64 lowercase hex characters>", "size_bytes": 1234},
    "current": {"sha256": "<64 lowercase hex characters>", "size_bytes": 1250}
  }
}
```

The existing `registry`, `added`, `removed`, `changed`, and `review_required` fields remain unchanged.

## Verification

The Python unit tests cover exact-byte SHA-256 calculation, confirm that changing snapshot bytes changes the fingerprint, and verify that parsed records and provenance metadata are produced from the same byte snapshot. The single-read regression test also asserts that `Path.read_bytes()` is called exactly once for a snapshot load. Existing CSV schema, prefix-family, duplicate, malformed-row, and empty-snapshot tests remain required.

## Deferred

Source URL, retrieval timestamp, signer identity, signature verification, and automated snapshot acquisition are not included. They require a separately reviewed provenance format and trust model; they must not be inferred from local filenames or machine clocks.


## API boundary

Use `load_registry_snapshot()` whenever both parsed records and provenance are required. There is intentionally no standalone path-based metadata helper: hashing a second read of the same path can describe bytes different from those parsed. Compatibility callers that need records only may continue using `load_registry()`.
