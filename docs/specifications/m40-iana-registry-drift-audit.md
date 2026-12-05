# M40 — IANA Registry Drift Audit

**Status:** Implemented; CI verification required before merge  
**Area:** Network policy maintenance and review tooling  
**Parent:** M39 IANA Special-Purpose Address Filtering

## Objective

Make changes to the IANA IPv4 and IPv6 special-purpose registries visible before maintainers change VRTc's outbound-address policy. The audit is an offline comparison tool: it never changes runtime policy or downloads data during a Fetcher request.

## Tool

`scripts/iana_registry_drift.py` compares a previously reviewed CSV snapshot with a newly obtained CSV snapshot. It keys records by Address Block and reports added, removed, and changed records for Name, Destination, Globally Reachable, Forwardable, and Reserved-by-Protocol.

Example:

```sh
python3 scripts/iana_registry_drift.py --registry ipv4 --baseline registry/ipv4-reviewed.csv --current /tmp/iana-ipv4-special-registry.csv
python3 scripts/iana_registry_drift.py --registry ipv6 --baseline registry/ipv6-reviewed.csv --current /tmp/iana-ipv6-special-registry.csv
```

The tool validates required columns, rejects duplicate prefixes, normalizes whitespace, and emits deterministic JSON. A non-empty report sets `review_required: true`; it does not automatically fail or modify code because registry changes require human policy review.

## Security and operational boundaries

- No network access is performed by the tool.
- No registry data is consumed by the runtime.
- No generated change is automatically applied to the Rust classifier.
- Snapshot acquisition, provenance, and approval remain explicit maintainer steps.
- Malformed or ambiguous CSV input exits non-zero.

## Verification

Unit tests cover additions, removals, field changes, duplicate prefixes, missing columns, and whitespace normalization. CI runs these tests as part of repository checks.

## Sources

- [IANA IPv4 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv4-special-registry)
- [IANA IPv6 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv6-special-registry)
- [RFC 8190 — Updates to the Special-Purpose IP Address Registries](https://www.rfc-editor.org/rfc/rfc8190.html)
