# M39 — Conservative Special-Purpose Address Filtering

**Status:** Implemented on development branch; CI verification required before merge  
**Area:** Network Engine / outbound destination policy  
**Parent boundaries:** M23 Native Network Infrastructure, M24 Fetcher & Network Integration, M38 Per-Hop Network Policy Tests

## Objective

Correct overly broad and incomplete special-purpose address checks without weakening the Fetcher's fail-closed SSRF boundary.

## Implementation

- Narrow the IPv4 `192.0.0.0` check from the entire `192.0.0.0/16` to `192.0.0.0/24`.
- Reject the deprecated `192.88.99.0/24` 6to4 relay block.
- Reject IPv6 `2001::/23`, which the current IANA special-purpose registry identifies as an IETF protocol-assignment block with non-global default properties.
- Preserve existing private, loopback, link-local, multicast, unspecified, documentation, benchmarking, and non-global-unicast checks.
- Add positive and negative regression cases around the IPv4 prefix boundary and IPv6 `2001::/23` boundary.

The prefix-wide IPv4 and IPv6 denials are deliberately conservative. In particular, they may reject individual exceptional addresses within those prefixes that the IANA registry marks globally reachable. This avoids maintaining a fragile hand-written exception list in the security-critical runtime. The policy does not claim exact per-address equivalence with every IANA registry row.

## Authoritative references

Registry snapshots consulted on 2026-12-03; both registries report a last-updated date of 2025-10-09:

- [IANA IPv4 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv4-special-registry)
- [IANA IPv6 Special-Purpose Address Registry](https://www.iana.org/assignments/iana-ipv6-special-registry)
- [IANA IPv6 Global Unicast Address Assignments](https://www.iana.org/assignments/ipv6-unicast-address-assignments)

## Security and compatibility

- No runtime registry fetch or network dependency is introduced.
- DNS answer-set validation remains fail-closed: one rejected address rejects the complete set.
- No public API, provider contract, language SDK, or dependency changes.
- Some globally reachable exceptions inside broad special-purpose prefixes may be conservatively denied; this is an explicit safety/reachability trade-off.

## Acceptance criteria

1. Addresses in `192.0.0.0/24` and `192.88.99.0/24` are rejected.
2. Addresses such as `192.0.1.1` and `192.1.1.1` are not rejected solely by the narrowed `192.0.0.0/16` rule.
3. IPv6 `2001::/23` is rejected, while an address immediately outside it (for example `2001:200::1`) remains eligible under the existing global-unicast checks.
4. Existing mixed-answer-set rejection remains unchanged.
5. Formatting, Clippy, workspace tests, and repository/specification checks pass.

## Verification

Focused Network Engine tests and full CI are the merge gate. No live DNS lookup is needed for the new classification tests.
