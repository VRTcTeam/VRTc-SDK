# M36 — Fetcher Redirect Target Validation

**Status:** Implemented; CI verification runs with this change  
**Engines:** `engine.vrtc.fetcher`, `engine.vrtc.network`  
**Parent boundary:** M24 Fetcher & Network Policy Integration and M33–M35 Fetcher TLS enforcement and verification

## Objective

The Fetcher follows redirects manually so it can re-evaluate route policy, DNS, address pinning, and TLS settings for every hop. M36 makes the redirect-target validation boundary explicit and adds focused regression coverage for URL resolution, downgrade protection, and the HTTP client's no-auto-follow configuration.

## Implementation

- Extract redirect target resolution and validation into one private helper used by the production Fetcher loop.
- Resolve relative `Location` values against the current URL.
- Continue to allow valid HTTP-to-HTTPS and cross-origin redirects.
- Reject HTTPS-to-HTTP downgrades before the next hop is attempted.
- Reuse the existing URL validator to reject unsupported schemes, embedded credentials, and non-standard ports; malformed relative/absolute targets return structured validation errors.
- Test the exact redirect status set handled by the Fetcher.
- Exercise the shared reqwest client builder against a loopback HTTP server and prove that it returns the initial redirect response instead of following the `Location` automatically.

## Security and compatibility

- The production request loop still plans a route, resolves a public destination, pins the selected address, and creates a fresh client for each hop. The extracted helper does not replace those per-hop checks.
- Automatic redirects remain disabled. Redirects are followed only by the explicit Fetcher loop after target validation.
- HTTPS downgrade protection remains fail-closed.
- The loopback test targets the private reqwest builder and does not invoke the production Fetcher URL/DNS path; it does not create a production exception for private or loopback destinations.
- No public API, configuration field, dependency, provider contract, or response schema changes.
- The existing OpenSSL prerequisite remains specific to the M34/M35 TLS integration tests; the M36 HTTP redirect test uses only the Rust standard library and loopback networking.

## Acceptance criteria

1. Relative redirect targets resolve against the current URL.
2. Valid HTTP-to-HTTPS and cross-origin redirect targets are accepted.
3. HTTPS-to-HTTP redirects return `HTTPS_DOWNGRADE_BLOCKED`.
4. Unsupported schemes, embedded credentials, non-standard ports, and malformed redirect targets are rejected with structured errors.
5. The Fetcher recognizes only 301, 302, 303, 307, and 308 as redirect statuses.
6. The shared reqwest client builder does not automatically follow a redirect response.
7. Production per-hop route planning, public-address DNS validation/pinning, TLS minimum enforcement, certificate validation, body limits, and proxy fail-closed behavior remain intact.
8. Rust formatting, targeted Fetcher tests, Clippy, and repository CI pass before merge.

## Explicit non-goals

- Allowing loopback/private-address fetching in production or weakening DNS/SSRF controls for tests.
- Implementing proxy transport or changing redirect method semantics.
- Following redirects inside reqwest or allowing redirects to bypass per-hop policy checks.
- Adding new public Fetcher methods or SDK client APIs.
- Claiming that a validated redirect destination is trustworthy beyond the existing network and TLS policies.
