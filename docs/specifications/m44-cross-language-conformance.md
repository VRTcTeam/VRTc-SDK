# M44 — Cross-Language Manifest Conformance

Version 1 `size_bytes` is limited to the inclusive range 0 through 9,007,199,254,740,991 (`2^53 - 1`). This is the maximum integer exactly represented by JavaScript numbers. Python and Rust must enforce the same upper bound as TypeScript to prevent cross-language precision loss.

Rust and Python tests cover the maximum accepted value and the first rejected value. TypeScript continues to validate with `Number.isSafeInteger`.

This schema constraint does not change retrieval, provider, Fetcher, or Network Engine behavior. SHA-256 verifies byte consistency, not publisher identity.
