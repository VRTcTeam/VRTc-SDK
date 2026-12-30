# M44 — TypeScript Registry Manifest Consumer

## Status

Initial TypeScript implementation.

## Scope

The TypeScript SDK provides an offline version 1 manifest codec that uses the
same byte-level contract and shared IPv4 fixture as the Python and Rust
implementations. It accepts caller-supplied snapshot bytes and does not fetch
registry data.

## API

- `createRegistryManifest(registry, snapshot)` computes SHA-256 and exact byte
  length from the supplied `Uint8Array`.
- `serializeRegistryManifest(manifest)` emits compact JSON in the canonical
  field order followed by exactly one LF.
- `parseAndVerifyRegistryManifest(source, expectedRegistry, snapshot)`
  validates one JSON document, rejects duplicate member names recursively,
  validates the version 1 schema, and compares the digest and byte length.

SHA-256 uses the Web Crypto API. The consumer requires a runtime that exposes
`globalThis.crypto.subtle`.

## Validation

The consumer accepts only `ipv4` and `ipv6`, schema version 1, a 64-character
lowercase hexadecimal digest, and a non-negative safe-integer byte length.
Unknown and missing fields are rejected. Duplicate names are compared after
JSON escape decoding, including in nested objects. Trailing non-JSON data is
rejected by JSON parsing.

JavaScript numbers cannot represent every unsigned 64-bit integer exactly.
The TypeScript consumer therefore rejects unsafe integer byte lengths rather
than silently rounding them. A manifest larger than the runtime's supported
typed-array limits cannot be verified by this client.

## Verification

Node's built-in test runner checks the shared IPv4 fixture, writer/consumer
round-trip, nested duplicates, escape-equivalent names, trailing data, and
registry/fingerprint mismatches. CI runs the test suite after compiling the
TypeScript source.

## Security boundary

This codec is offline and verifies consistency against the exact bytes supplied
by the caller. SHA-256 does not authenticate a publisher. Signing, key
distribution, and trust-store management remain deferred pending a separate
trust model. No Fetcher, Network Engine, provider, or retrieval policy changes
are made.
