# M39 — IANA Special-Purpose Address Filtering

**Status:** Implemented; CI verification required before merge  
**Area:** Network Engine outbound address classification  
**Parent boundaries:** M23 Native Network Infrastructure, M24 Fetcher & Network Integration, M38 Per-Hop Network Policy Tests

## Objective

Tighten the Network Engine's public-address classifier against special-purpose allocations that are not globally reachable, while correcting an IPv4 prefix check that was broader than the IANA allocation it intended to reject.

The classifier is used by the Network Engine's whole-answer-set DNS validation. The Fetcher continues to reject an entire DNS answer set when any returned address is not accepted.

## Changes

- Restrict the IPv4 192.0.0.0/24 protocol-assignment filter to its intended prefix, instead of unintentionally rejecting the broader 192.0.0.0/16.
- Preserve the two more-specific globally reachable IANA assignments 192.0.0.9/32 and 192.0.0.10/32.
- Reject deprecated 192.88.99.0/24 6to4 relay space.
- Treat 2001::/23 as non-global unless an explicit more-specific IANA allocation marks the destination globally reachable. Preserve the listed allocations: 2001:1::1/128, 2001:1::2/128, 2001:1::3/128, 2001:3::/32, 2001:4:112::/48, 2001:20::/28, and 2001:30::/28.
- Reject the 2002::/16 6to4 prefix because the registry does not give it an affirmative globally-reachable value; this is a conservative outbound-fetch policy.
- Reject the IPv6 documentation prefix 3fff::/20. The existing IPv6 global-unicast-only gate also continues to exclude the 5f00::/16 Segment Routing SID prefix, which lies outside 2000::/3.
- Keep existing private, loopback, link-local, multicast, documentation, shared-address, and benchmarking checks.

## Security and compatibility

- The change is limited to internal address classification; no public API or configuration field changes.
- DNS resolution remains timeout-bounded and deterministic.
- The Fetcher continues to pin one validated address per hop and repeat policy checks after redirects.
- The whole DNS answer set remains fail-closed if any address is rejected.
- No new dependency or provider-specific behavior is introduced.
- Some globally reachable special-purpose allocations are intentionally preserved where the IANA registry explicitly marks them as globally reachable.

## Verification

Regression tests cover rejected prefixes, positive exceptions, and boundary addresses immediately outside selected prefixes. The focused Network Engine tests, Rust formatting, Clippy, and workspace tests are required before merge.

## Registry references

- [IANA IPv4 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv4-special-registry)
- [IANA IPv6 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv6-special-registry)
- [RFC 9637 — Expanding the IPv6 Documentation Space](https://www.rfc-editor.org/rfc/rfc9637.html)
- [RFC 8190 — Updates to the Special-Purpose IP Address Registries](https://www.rfc-editor.org/rfc/rfc8190.html)

The registry is maintained externally. Revisit this policy when IANA allocations change; the runtime does not download registry data dynamically.
