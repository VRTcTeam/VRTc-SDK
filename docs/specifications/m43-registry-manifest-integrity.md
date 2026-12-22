# M43 — Registry Manifest Integrity Verification

## Status

Initial implementation.

## Purpose

Allow an offline registry audit to verify that a supplied CSV snapshot matches a separately stored, versioned manifest before its records are used for drift comparison.

## Version 1 manifest

Each manifest is UTF-8 JSON with exactly these fields:

```json
{
  "schema_version": 1,
  "registry": "ipv4",
  "sha256": "<64 lowercase hexadecimal characters>",
  "size_bytes": 1234
}
```

The registry value is either `ipv4` or `ipv6`. The digest is computed over the exact original CSV bytes, and size_bytes is the exact byte length. Boolean values are not accepted as integers for schema_version or size_bytes.

## CLI

The existing offline audit accepts optional independent arguments:

- `--baseline-manifest PATH`
- `--current-manifest PATH`

When supplied, each manifest must match the corresponding snapshot's family, SHA-256, and byte length. Omitting either option preserves the existing M40–M42 behavior.

## Failure behavior

Malformed JSON, duplicate JSON object member names, unsupported schema versions, missing or unknown fields, invalid digests, invalid byte lengths, family mismatches, and fingerprint/length mismatches fail through the existing CLI error path. No drift report is emitted after a verification failure.

## Security boundary

Manifest verification proves consistency between a local manifest and the bytes read for the audit. It does not prove who created the manifest or authenticate an IANA publisher. Manifests are local inputs; the tool performs no network access, does not download snapshots, and does not modify the runtime Network Engine or address classifier.

## Verification

Unit tests cover a matching manifest and rejection of duplicate JSON member names, digest, byte-length, family, and schema-shape mismatches. Existing strict CSV, prefix-family, duplicate, empty-snapshot, and single-read provenance tests remain required.

## Deferred

Manifest signing, publisher identity, trust-store management, key rotation, and automatic snapshot acquisition require a separately reviewed trust model and are intentionally excluded.

## Deterministic manifest generation

The registry tool can create a version 1 manifest from the exact metadata returned by the single-read snapshot loader:

- `--write-baseline-manifest PATH`
- `--write-current-manifest PATH`

Generated manifests use UTF-8, compact JSON, lexicographically sorted member names, and one trailing LF. Output creation is exclusive: an existing path is never overwritten. Output paths must be distinct from each other and from every input path. Generation remains offline and does not imply publisher authentication.
