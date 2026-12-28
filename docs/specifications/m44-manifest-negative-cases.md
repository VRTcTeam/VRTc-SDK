# M44 Manifest Parser Negative Cases

This specification supplements the version 1 registry manifest contract with
parser-level rejection cases. It does not change the manifest schema or its
canonical serialization.

## Required rejection behavior

A conforming consumer must reject:

- duplicate object member names at any nesting depth, including names that
  become equal after JSON escape decoding (for example, `"registry"` and
  `"\\u0072egistry"`);
- trailing non-whitespace data after the single JSON document;
- unknown manifest fields, missing required fields, and malformed values;
- a registry-family mismatch or a snapshot digest/byte-length mismatch.

Duplicate detection must happen before conversion to a map or typed structure
that could discard repeated members. Names are compared after JSON string
escape decoding, as required for equivalent JSON member names.

## Regression coverage

The Rust `vrtc-manifest` integration tests cover nested duplicates,
escape-equivalent duplicate names, and trailing JSON data. Existing unit tests
cover top-level duplicates, unknown fields, registry mismatch, and fingerprint
mismatch. The shared v1 fixture remains the positive byte-level conformance
case.

These checks are local parsing and verification only. They do not fetch
snapshots, relax retrieval policy, or establish publisher authenticity.
