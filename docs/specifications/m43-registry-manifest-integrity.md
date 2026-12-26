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


## M44 — Shared version 1 serialization fixture (initial)

The first M44 compatibility artifact is a language-neutral golden fixture at
`tests/fixtures/registry-manifests/v1/ipv4.json`. Its bytes are the canonical
version 1 representation: UTF-8, ASCII JSON member names and values, member
names in ascending Unicode/code-point order (`registry`, `schema_version`,
`sha256`, `size_bytes`), no insignificant whitespace, and exactly one LF
after the closing brace. The fixture represents the CSV bytes used by the
Python regression test and binds their SHA-256 and byte length.

Implementations in other languages must reproduce these exact bytes for the
same values, reject duplicate object member names before accepting a manifest,
and validate the same schema and fingerprint constraints. The fixture is a
contract artifact, not evidence that Rust or other language consumers are
implemented yet. Shared negative fixtures and cross-language consumers remain
future M44 work.


## M44 — Rust consumer (initial)

The `vrtc-manifest` workspace crate implements the version 1 manifest codec.
Its public API accepts caller-owned snapshot bytes and an explicit registry
family; it performs no network access or filesystem reads.

The codec:
- computes SHA-256 over the exact supplied bytes and records their byte length;
- accepts only `ipv4` and `ipv6` registry families;
- requires schema version 1, a 64-character lowercase hexadecimal digest,
  and a non-negative byte length;
- rejects duplicate JSON object member names before typed deserialization;
- rejects unknown or missing fields; and
- emits UTF-8 compact JSON in canonical field order followed by exactly one LF.

The Rust golden test reproduces the shared IPv4 fixture byte-for-byte. The
codec does not establish publisher authenticity; signing and trust management
remain deferred pending a separate trust model.
