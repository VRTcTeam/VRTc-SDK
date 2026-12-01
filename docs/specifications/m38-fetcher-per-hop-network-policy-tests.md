# M38 — Fetcher Per-Hop Network Policy Integration Tests

**Status:** Implemented; CI verification required before merge  
**Area:** Fetcher and Network Engine security integration  
**Parent boundaries:** M24 Fetcher & Network Integration, M33 TLS Minimum Enforcement, M36 Redirect Target Validation

## Objective

The Fetcher already performs route planning, public DNS resolution, address pinning, and TLS client construction inside its redirect loop. M38 adds deterministic integration coverage for that complete per-hop ordering and for fail-closed behavior when a later hop is rejected by network policy.

## Implementation

- Introduce a private Fetcher network-policy trait used by the production NetworkEngine implementation.
- Keep the public FetchEngine constructors and public API unchanged.
- Exercise the real Fetcher request loop with a test-only recording policy and loopback HTTP servers.
- Assert that both the initial destination and a cross-origin redirect destination receive independent route-planning and public-resolution calls.
- Assert that each hop's client connects to the address returned by that hop's policy resolution: the test uses synthetic hostnames that resolve only through the private test policy to a loopback server, and verifies both requests complete.
- Keep the route TLS minimum wired into each hop's client builder. TLS negotiation behavior is covered by the M34 local handshake tests; M38 does not separately test a TLS-version transition across multiple redirect hops.
- Assert that a second-hop policy rejection stops the chain before a request is sent to the rejected destination.
- Extract the Network Engine's whole-answer-set public-address check into one helper used by both configured public DNS resolution and the Fetcher's strict resolve_public entry point; test that a mixed public/private DNS answer set is rejected.

The test-only additional port allowance is passed only to a private Fetcher helper. The public fetch method continues to accept only the existing standard HTTP and HTTPS ports.

## Security and compatibility

- Reqwest automatic redirects remain disabled.
- Production Fetcher calls continue to use the configured NetworkEngine directly.
- DNS policy remains fail-closed: any non-public address in the answer set rejects the entire set.
- Each redirect hop repeats route planning, strict public DNS resolution, address pinning, and TLS minimum application.
- The test policy and loopback address mapping are private to unit tests; no public policy bypass or relaxed production setting is introduced.
- No new dependencies, public configuration fields, or language SDK contract changes.

## Acceptance criteria

1. A local two-hop HTTP integration test observes one route-planning and one strict-resolution call for each destination.
2. The test confirms the second request is sent only after the second hop's policy checks succeed.
3. A second-hop policy rejection is returned before any request reaches that destination.
4. The Network Engine rejects a mixed public/private DNS answer set as a whole.
5. Existing Fetcher URL validation, redirect, TLS, certificate, hostname, and body-limit tests remain intact.
6. Formatting, Clippy, workspace tests, and repository/specification checks pass.
7. Documentation distinguishes the per-hop TLS configuration path from the separate M34 TLS handshake verification; M38 does not claim a multi-hop TLS transition test.

## Verification

The focused Rust Fetcher and Network tests plus the full workspace CI are the merge gate. No live external destination or public DNS dependency is used by the new integration tests.
