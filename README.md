# VRTc SDK

**VRTc** is a provider-agnostic, polyglot **Multi-Engine Research & Retrieval SDK**.

It coordinates search, discovery, crawling, fetching, browser rendering, extraction, indexing, retrieval, evidence verification, and research workflows through one consistent SDK interface.

> Project status: Rust core contracts, hybrid registry, integrated runtime façade, provider-agnostic Search Engine and native RRF Metasearch, native URL Frontier & Scheduler, policy-constrained HTTP Fetcher, native HTML Extraction, embedded BM25 Document Index, native hybrid Retrieval & Reranking, and native Human Feedback & Evaluation, and native policy-aware Crawler orchestration, and native Delta & Content Versioning, and native Evidence Provenance & Verification, and native Storage & Database Engine, and native Job Queue & Processing Lifecycle, and initial native Research Planner & Orchestration Graph, and initial native Monitoring & Observability telemetry, and initial native Security & Retrieval Policy engine, and initial native WARC Web Archive engine, and initial native offline Browser Rendering Engine, and initial native DNS/TLS/route-planning infrastructure are implemented. Initial Search Engine HTTP router and first TypeScript/Python clients are implemented.

## Project principles

- **VRTc-owned core:** external services are optional integrations, not the identity or mandatory foundation of VRTc.
- **Provider-agnostic:** engines and providers implement stable VRTc contracts.
- **Polyglot SDK:** language clients share canonical API and data contracts.
- **Composable execution:** subsystems can be used independently or orchestrated as a research workflow.
- **Free-first:** local and self-hostable components should be viable defaults; external services may have their own costs and terms.
- **Responsible retrieval:** integrations must respect authorization, applicable access policies, rate limits, and service terms.

## Architecture decisions

| Area | Decision |
|---|---|
| Architecture | Polyglot |
| Core runtime | Rust |
| First subsystem | Search Engine |
| Primary deliverable | SDK |
| Engine/provider registration | Hybrid: static and dynamic |

### Runtime architecture

1. **Language SDKs** — idiomatic clients for supported languages.
2. **API and protocol layer** — stable public interfaces and internal contracts.
3. **VRTc Core Runtime (Rust)** — lifecycle, configuration, registry, and execution foundations.
4. **Research orchestration** — planning, scheduling, jobs, and events.
5. **Engine subsystems** — search, metasearch, crawling, fetching, rendering, extraction, indexing, retrieval, verification, and related capabilities.
6. **Adapters and infrastructure** — optional providers, storage, queues, and other integrations.

The system should begin as a modular runtime. Components should become separate processes or services only when there is a clear operational reason.

## Engine and provider registration

VRTc uses a **hybrid registration model**:

- **Static registration:** built-in engines and providers are registered during runtime initialization.
- **Dynamic registration:** trusted custom engines and provider adapters can be registered while the runtime is running.
- **Unified catalog:** the planner and orchestrator discover capabilities through one registry interface.

Registration does not imply unrestricted native code loading. Dynamic components must pass validation and policy checks. Any future plugin execution model must enforce explicit permissions and isolation; WebAssembly may be evaluated as one plugin boundary.

The M1 baseline is documented in [Core Contracts & Registry Specification](docs/specifications/m1-core-contracts-and-registry.md). The runtime integration is described in [Runtime & Registry Integration](docs/specifications/m2-runtime-integration.md). The broader native-engine research, including crawler/search systems and human-feedback workflows, is in [Native Engine Landscape Research](docs/research/native-engine-landscape.md).

## Initial subsystem: Search Engine

The first subsystem is a VRTc-owned orchestration layer with provider-neutral contracts.

Implemented foundation:

- async provider interface and runtime registration;
- optional Geekflare Search API adapter for web, news, and image result sources;
- bounded concurrent provider dispatch;
- per-provider timeout and failure isolation;
- query normalization and request validation;
- result normalization, URL deduplication, ranking, and result limits;
- language, domain, and publication-date filters;
- provider provenance and structured provider-level errors.

The VRTc Search Engine coordinates search. A **provider adapter** translates a particular external or local search capability into VRTc's contract. **Metasearch** is the multi-source aggregation capability and remains conceptually distinct from an individual provider.

External search services are optional adapters. The core SDK does not require a paid provider to exist. The current implementation does not include a built-in public-web index or claim to search the internet without a configured provider.

## Native Metasearch & Federated Search

VRTc's native Metasearch capability fans out queries to registered local or remote search sources, isolates per-source timeouts/failures, filters results, deduplicates canonical URLs, and fuses source-local rankings using Reciprocal Rank Fusion. It does not compare raw relevance scores from unrelated providers. Source ranks and original source scores remain available as metadata. Search and Metasearch share one source registry and concurrency policy. See [M12 Native Metasearch Specification](docs/specifications/m12-native-metasearch.md).

## Native URL Frontier & Scheduler

The runtime now statically registers a VRTc-owned URL Frontier Engine. It provides URL canonicalization and deduplication, bounded pending/in-flight queues, priority scheduling, maximum crawl depth, per-host politeness delays, lease expiry and recovery, retry budgets, and terminal completion/failure tracking. The frontier does not fetch pages; HTTP fetching, browser rendering, and parsing remain separate engine responsibilities. See [Native Engine Landscape Research](docs/research/native-engine-landscape.md).

## Native HTTP Fetcher

The runtime also statically registers a VRTc-owned HTTP Fetcher. It supports public HTTP(S) destinations, DNS address checks and pinning, manual redirect revalidation, HTTPS downgrade blocking, enforced Network Engine minimum TLS versions, bounded time/body size, and response provenance. It is deliberately separate from URL scheduling, browser rendering, and extraction. See [M7 Native HTTP Fetcher Specification](docs/specifications/m7-native-http-fetcher.md).

## Native Browser & Rendering Engine

VRTc includes an isolated Chromium renderer for already-fetched HTML snapshots. It evaluates the source URL through the Policy Engine, loads the supplied HTML into `about:blank`, disables JavaScript, injects a restrictive offline CSP, and returns the rendered DOM and title. It does not navigate to source sites or fetch subresources; a local Chromium executable must be installed separately. See [M22 Native Browser Rendering Specification](docs/specifications/m22-native-browser-rendering.md).

## Native WARC Web Archive Engine

VRTc now has a bounded in-memory WARC/1.1 response archive with UUID record IDs, capture timestamps, normalized target URLs, filtered response headers, bounded retention, lookup, and WARC export. It archives responses supplied by callers; automatic Fetcher/Crawler capture and durable storage are future work. See [M21 Native Web Archive Specification](docs/specifications/m21-native-web-archive.md).

## Native Security & Retrieval Policy

VRTc now has a shared policy decision engine for HTTP(S) schemes, credential-free URLs, host allow/deny rules, private-address blocking, same-origin crawl scope, depth limits, and explicit robots approval. DNS resolution, redirect revalidation, and robots parsing remain enforced by the Fetcher and Crawler; this policy layer complements rather than replaces those controls. See [M20 Native Security Policy Specification](docs/specifications/m20-native-security-policy.md).

## Native Monitoring & Observability

VRTc now includes bounded in-process counters, gauges, cumulative histograms, and a rolling operational-event buffer. Metric cardinality and labels are bounded; event records store component IDs, event codes, severity, and timestamps rather than raw request payloads. This is an initial telemetry store, not yet an OpenTelemetry exporter, distributed tracing backend, or durable metrics database. See [M19 Native Observability Specification](docs/specifications/m19-native-observability.md).

## Native Research Planner & Orchestration Graph

VRTc now creates bounded deterministic research DAGs from a query, source limit, crawl opt-in, and optional human-review gate. Plans declare capability IDs, dependencies, deterministic topological order, and parallel groups. The planner does not execute jobs or perform network/model calls; M17 queue and the underlying engines remain the execution layer. See [M18 Native Research Planner Specification](docs/specifications/m18-native-research-planner.md).

## Native Job Queue & Processing Lifecycle

VRTc includes a bounded job queue with priority scheduling, worker leases, generation-bound acknowledgements, retries, dead-letter handling, expired-lease recovery, and optional persistence through the shared Storage Engine. Delivery is at-least-once. The current queue coordinates workers within one runtime; it is not a distributed broker or worker executor. See [M17 Native Job Queue Specification](docs/specifications/m17-native-job-queue.md).

## Native Storage & Database Engine

VRTc provides a namespaced key-value storage contract with bounded keys/values/scans, atomic batches, an in-memory default, and an optional local redb backend selected through `RuntimeConfig.storage_path`. The redb backend is experimental/beta upstream. Existing Delta, Evidence, Feedback, and Frontier state stores have not yet been migrated, so this does not make all runtime state durable. See [M16 Native Storage Specification](docs/specifications/m16-native-storage-engine.md).

## Native Evidence Provenance & Claim Verification

VRTc keeps claims, source evidence, explicit assessments, and verification summaries as separate records. It validates source provenance fields, stores excerpts and caller-supplied SHA-256 fingerprints, records human/rule/model-assisted assessments, and reports `Supported`, `Contradicted`, `Mixed`, `NeedsReview`, or `InsufficientEvidence` under transparent thresholds. It does not pretend that source count or an LLM confidence score proves truth. Initial storage is bounded and in-memory. See [M15 Native Evidence Specification](docs/specifications/m15-native-evidence-verification.md).

## Native Delta & Content Versioning

VRTc fingerprints extracted title, description, and content with SHA-256, detects created/modified/unchanged observations, stores bounded version history, and computes bounded line diffs. Whitespace-only changes do not create new versions; metadata changes are tracked separately. The Crawler records snapshots after successful index writes and reports delta outcomes. The initial history store is in-memory. See [M14 Native Delta Specification](docs/specifications/m14-native-delta-versioning.md).

## Native Policy-Aware Crawler

VRTc now composes the Frontier, public-address HTTP Fetcher, robots.txt policy, HTML Extraction, and Tantivy-backed Index into a bounded sequential crawler. It honors user-agent-specific robots rules, caches policies, fails closed on unreachable or malformed robots responses, limits link discovery to the same origin by default, and reports retries and crawl outcomes. It processes HTML/XHTML only; JavaScript rendering and document-format parsing remain separate engines. See [M13 Native Crawler Orchestration](docs/specifications/m13-native-crawler-orchestration.md).

## Native Human Feedback & Evaluation

The runtime statically registers a VRTc-owned human review engine. It creates and lists bounded review tasks, records versioned 0–3 graded relevance judgments, preserves independent reviewer labels, flags material disagreement for adjudication, and evaluates rankings with Precision@k, Recall@k, MRR, nDCG@k, exact agreement rate, and disagreement counts. The initial store is in-memory; authentication, durable persistence, rubric text, reviewer UI, and HTTP/SDK methods remain host/integration responsibilities. See [M11 Native Human Feedback Specification](docs/specifications/m11-native-human-feedback.md).

## Initial HTTP API

The `vrtc-api` crate exposes an embeddable Axum router with `POST /v1/search`, `GET /v1/providers`, and `GET /v1/health`. `router_with_runtime` accepts the unified `VrtcRuntime`, so the HTTP surface uses the same registry-backed Search Engine instance as embedded callers. The host application remains responsible for listener lifecycle, TLS, authentication, authorization, and rate limiting. See [M4 HTTP API Contract](docs/specifications/m4-http-api.md).

## Core contracts

The shared Rust contracts include component descriptors, capabilities, structured errors, and search request/result models. The language-neutral contract specification covers:

- ResearchRequest
- ResearchJob
- EngineDescriptor
- ProviderDescriptor
- SearchQuery
- SearchResult
- Source
- Document
- Evidence
- RetrievalResult
- ResearchResult
- EngineEvent
- VRTcError

Contracts should carry stable identifiers, schema versions, timestamps where relevant, structured status and error information, and source provenance.

## Language SDK clients

Initial client packages are available for [TypeScript](sdks/typescript/README.md) and [Python](sdks/python/README.md). Both target the same HTTP contract and expose search, provider discovery, and health operations. The remaining selected language ecosystem will be added incrementally, with each client following the canonical contracts.

## Protocol direction

- **REST + OpenAPI** for the public HTTP API and generated client support.
- **Protobuf + gRPC** for typed internal service communication where needed.
- **WASM Component Model + WIT** as a possible interface for isolated plugins.

These are architecture choices under specification, not claims that the protocols are already implemented.

## Language ecosystem

The selected SDK ecosystem contains 19 entries:

Python, Elixir, Assembly, JavaScript, Java, Markdown, TypeScript, Rust, C#, Go, C++, Kotlin, SQL, Ruby, Lua, PHP, Dart, Julia, and Haxe.

Not every entry is intended to implement every subsystem. Markdown and SQL are supporting interface/data languages rather than general-purpose SDK implementation targets.

## Planned subsystem landscape

1. Crawler Engine
2. Search Engine
3. Metasearch Engine
4. Delta & Change Detection Engine
5. URL Frontier & Scheduler
6. HTTP Fetcher Engine
7. Browser & Rendering Engine
8. Proxy & Network Routing Engine
9. DNS & TLS Infrastructure
10. Parsing & Extraction Engine
11. Indexing Engine
12. Retrieval & Reranking Engine
13. Web Archive Engine
14. Storage & Database Engine
15. Queue & Distributed Processing Engine
16. Research & Agent Orchestration
17. Evidence & Verification Engine
18. Monitoring & Observability Engine
19. Security & Policy Engine
20. Provider Integration Engine

This is a target architecture, not a statement that all subsystems are available today.

## Development roadmap

| Milestone | Focus | Status |
|---|---|---|
| M0 | Architecture and project specification | Baseline established |
| M1 | Core contracts and registry specification | Specification baseline drafted |
| M2 | Rust core foundation, registry, and runtime integration | Initial implementation committed |
| M3 | First Search Engine implementation | Initial provider-agnostic engine committed and runtime-integrated |
| M4 | Initial public HTTP API router | Router baseline implemented |
| M5 | Language SDK clients and provider adapters | Initial TypeScript and Python clients implemented |
| M6 | Additional research and retrieval subsystems | Planned |
| M7 | Hardening, documentation, compatibility, and releases | Planned |

## CI/CD

GitHub Actions runs repository checks and Rust formatting, Clippy, and workspace tests. The repository also includes CodeQL workflow analysis, dependency review, OpenSSF Scorecard reporting, Dependabot updates, and tag-triggered source releases.

A green CI run is required before describing a commit as verified. The current implementation is an early SDK foundation, not a production-ready hosted search service.

## Security

Do not commit credentials or local environment files. Use repository or environment secrets for CI credentials. See [SECURITY.md](SECURITY.md) for vulnerability reporting guidance.

## Repository status

VRTc is under active development. APIs and implementation details may evolve through documented design decisions and versioned contracts.

No provider credentials are required to build the core contracts or Search Engine. Provider integrations must be configured explicitly by the operator.


## Native network infrastructure (M23)

The Rust runtime includes a native DNS, TLS policy, and outbound route-planning engine. DNS resolution is timeout-bounded and can reject mixed public/private answer sets; TLS certificate validation is mandatory; proxy selection is explicit and host-rule based. The current proxy API produces a route plan only: the HTTP Fetcher does not yet consume proxy routes. See [M23 Network Infrastructure Specification](docs/specifications/m23-native-network-infrastructure.md) for the security boundary and deferred transport integration.


## Fetcher & Network Policy Integration (M24)

The runtime now shares one configured Network Engine with the HTTP Fetcher. Each request hop performs bounded DNS resolution, rejects non-public address sets, pins the selected validated address, and revalidates route policy after redirects. Proxy routes fail closed until the Fetcher can apply them without delegating destination DNS/IP policy to an untrusted proxy. See [M24 Fetcher & Network Integration Specification](docs/specifications/m24-fetcher-network-integration.md).


## Technology research framework

VRTc evaluates engines, providers, and supporting technologies through the seven-rule framework: implementation, adaptation, adoption, recreation, use, lawful system reverse engineering, and systematic benchmarking. The framework covers search, crawlers, spiders, scrapers, browser engines (Chromium/Blink, WebKit, Gecko), headless execution, extraction, and document-to-Markdown conversion.

- [M25 Technology & Provider Research Framework](docs/specifications/m25-technology-provider-research-framework.md)
- [Technology Evaluation Matrix](docs/research/technology-evaluation-matrix.md)

External providers are optional integrations, not mandatory dependencies. Research and integration decisions must preserve policy enforcement, provenance, licensing review, security boundaries, and reproducible measurements.

## Browser Engine Abstraction (M26)

The browser crate now exposes a backend-neutral `BrowserEngine` contract, explicit engine metadata/capabilities, and an in-process `BrowserEngineRegistry`. The existing `chromiumoxide` renderer is the first registered backend and retains its fetched-snapshot-only, JavaScript-disabled, offline-CSP, policy-gated behavior. WebKit and Gecko are represented as research targets only; they are not implemented backends.

- [M26 Browser Engine Abstraction Specification](docs/specifications/m26-browser-engine-abstraction.md)



## Browser Render Capacity & Backpressure (M27)

Browser rendering now has a per-renderer concurrency limit and bounded queue wait. The default is two simultaneous render operations with a five-second capacity wait. Requests rejected by input validation or URL policy do not consume a render slot. This is an in-process admission limit, not a distributed quota or browser process pool.

- [M27 Browser Render Capacity Specification](docs/specifications/m27-browser-render-capacity.md)


## Browser Cleanup Deadlines (M28)

Browser renderer shutdown is now bounded by the configured per-operation timeout. Browser close failures and timeouts return stable structured errors on otherwise successful renders, while the event-handler task is explicitly aborted and awaited within a bounded interval. Render failures retain precedence over cleanup failures so the primary operation error is not masked.

- [M28 Browser Cleanup Deadlines Specification](docs/specifications/m28-browser-cleanup-deadlines.md)


## Browser Render Operation Deadline (M29)

Browser rendering now shares one operation deadline across render-capacity admission, Chromium launch, page creation, JavaScript policy application, snapshot rendering, DOM extraction, and title retrieval. The configured `operation_timeout_ms` is a total active-operation budget rather than a fresh timeout granted to every stage. Browser shutdown still receives a separate bounded cleanup grace period after success or failure, so cleanup is attempted even when the operation deadline expires.

- [M29 Browser Render Operation Deadline Specification](docs/specifications/m29-browser-operation-deadline.md)

## Cancellation-Safe Browser Render Supervision (M30)

Browser rendering now acquires a render-capacity permit before spawning an owned Tokio task, keeping queued requests out of the detached-task pool. The worker returns results through a oneshot channel; if the caller cancels by dropping its render future, the worker retains ownership of the browser lifecycle, render-capacity permit, M29 operation deadline, and M28 bounded cleanup path. This prevents ordinary caller cancellation from bypassing cleanup. It does not guarantee cleanup after runtime shutdown or process termination, and it does not replace operating-system child-process reaping.

- [M30 Browser Cancellation Supervision Specification](docs/specifications/m30-browser-cancellation-supervision.md)

## Chromium Child-Process Reaping (M31)

Browser shutdown now follows graceful close with explicit child-process wait/reaping. If a launched Chromium process does not exit within the cleanup interval, VRTc uses chromiumoxide's documented forced-kill-and-wait API under a separate bounded interval. Event-handler shutdown is still attempted when process cleanup fails. Externally connected browsers are not terminated because VRTc does not own their child process.

- [M31 Chromium Child-Process Lifecycle & Reaping Specification](docs/specifications/m31-chromium-process-reaping.md)

## Browser Supervisor Shutdown Coordination (M32)

The browser renderer now exposes an explicit asynchronous shutdown operation. It atomically closes render admission and waits for all already-admitted supervisor workers, including work whose original caller cancelled. The runtime façade exposes this as `shutdown_browser()`; hosts should await it before shutting down their Tokio runtime. Shutdown is idempotent and permanently closes that renderer instance. It does not shut down unrelated runtime engines or guarantee cleanup after abrupt process termination.

- [M32 Browser Supervisor Shutdown Specification](docs/specifications/m32-browser-supervisor-shutdown.md)


## Fetcher TLS Minimum Enforcement (M33)

The HTTP Fetcher now applies the shared Network Engine's minimum TLS version to each reqwest client it creates. TLS 1.2 and TLS 1.3 policy values are mapped to reqwest's rustls-backed connector configuration; certificate and hostname verification remain enabled. The policy is rebuilt for every redirect hop. This does not add proxy transport or change the existing public-address DNS pinning boundary. See [M33 Fetcher TLS Minimum Enforcement](docs/specifications/m33-fetcher-tls-minimum-enforcement.md).

## Fetcher TLS Handshake Integration Tests (M34)

The Fetcher now tests the reqwest TLS policy against local OpenSSL servers rather than checking only configuration construction. The focused test verifies TLS 1.2 acceptance under a TLS 1.2 minimum, rejection of a TLS 1.2-only server under a TLS 1.3 minimum, and TLS 1.3 acceptance under a TLS 1.3 minimum. It creates a temporary test CA and localhost certificate at runtime and keeps all traffic on loopback; production DNS and public-address policy are unchanged. Running this focused test requires the OpenSSL command-line tools. See [M34 Fetcher TLS Handshake Integration Tests](docs/specifications/m34-fetcher-tls-handshake-integration-tests.md).

## Fetcher Certificate & Hostname Verification Tests (M35)

The Fetcher TLS integration tests also verify that a server certificate signed by an untrusted test CA is rejected and that a trusted certificate for `localhost` cannot authenticate a different hostname. The tests use loopback-only OpenSSL servers and explicitly trust the generated test CA only in the positive-control cases; production certificate and hostname verification remain enabled and unchanged. See [M35 Fetcher Certificate & Hostname Verification Tests](docs/specifications/m35-fetcher-certificate-verification-tests.md).

## Fetcher Redirect Target Validation (M36)

The Fetcher now resolves each `Location` value through a dedicated validation path before advancing to the next request hop. Relative targets are resolved against the current URL; unsupported schemes, embedded credentials, non-standard ports, malformed targets, and HTTPS-to-HTTP downgrades are rejected. HTTP-to-HTTPS and valid cross-origin redirects remain supported. Reqwest automatic redirects stay disabled, so the Fetcher retains control of each hop and repeats route planning, public-address DNS validation/pinning, and TLS policy application before issuing the next request. Tests cover target validation and confirm the shared client builder returns a redirect response without following it automatically. The loopback test exercises the private client builder only; it does not weaken or bypass the production Fetcher's public-address policy. See [M36 Fetcher Redirect Target Validation](docs/specifications/m36-fetcher-redirect-validation.md).


## Repository Environment File Hygiene (M37)

The repository check now rejects tracked `.env` and `.env.*` files, while allowing the explicit `.env.example` and `.env.template` sample filenames. The tracked root `.env` file was removed from the current tree; existing `.gitignore` rules continue to exclude local environment files. Removing the current copy does not rewrite earlier Git history. See [M37 Repository Environment File Hygiene](docs/specifications/m37-repository-env-file-hygiene.md).


## Fetcher Per-Hop Network Policy Integration Tests (M38)

The Fetcher now has deterministic local integration coverage proving that every redirect hop is independently route-planned and resolved through the network-policy boundary. Synthetic hostnames are mapped only to a loopback test server, so the successful two-hop requests exercise the per-hop address-pinning path without public DNS. A rejected second-hop DNS policy stops the chain before a request is sent to that destination. The Network Engine's whole-answer-set validator also has a regression test proving that a mixed public/private DNS result is rejected rather than partially accepted. The production request loop continues to pass each hop's route TLS minimum to its client builder; actual TLS minimum negotiation remains covered by M34's local handshake tests, while M38 does not claim a separate multi-hop TLS-version transition test. The Fetcher test seam is private and does not alter production URL-port restrictions or public-address enforcement. See [M38 Fetcher Per-Hop Network Policy Tests](docs/specifications/m38-fetcher-per-hop-network-policy-tests.md).

## Network Special-Purpose Address Filtering (M39)

The Network Engine's public-address classifier now follows the IANA special-purpose registries more closely. It rejects deprecated IPv4 6to4 relay space, non-globally-reachable IPv6 protocol assignments and special-purpose prefixes, while preserving explicitly globally reachable more-specific allocations. The IPv4 192.0.0.0/24 check is also narrowed to its intended prefix, preserving 192.0.1.0/24 and the IANA exceptions 192.0.0.9/32 and 192.0.0.10/32. DNS answer-set validation remains fail-closed. See [M39 IANA Special-Purpose Address Filtering](docs/specifications/m39-iana-special-purpose-address-filtering.md).


## IANA Registry Drift Audit (M40)

The repository includes an offline tool for comparing reviewed IANA IPv4/IPv6 special-purpose registry CSV snapshots. It reports added, removed, and changed policy fields as deterministic JSON for maintainer review; it never downloads registry data during runtime or automatically changes the Network Engine classifier. See [M40 IANA Registry Drift Audit](docs/specifications/m40-iana-registry-drift-audit.md).


## Registry CSV Record Integrity (M41)

The offline IANA registry audit rejects malformed CSV records with extra or missing cells, non-empty rows without an Address Block, and header-only snapshots. Fully blank records are ignored. This prevents incomplete or truncated exports from silently appearing as valid registry changes; runtime Network Engine behavior is unchanged.


## Registry Snapshot Provenance (M42)

The offline IANA registry drift report records the exact-byte SHA-256 fingerprint and byte length of both input snapshots. These content-derived fields make a report traceable and reproducible without network access or clock-dependent metadata. Fingerprints identify the supplied files; they do not establish source authenticity or approve security-policy changes. See [M42 Registry Snapshot Provenance & Reproducibility](docs/specifications/m42-registry-snapshot-provenance.md).


## Registry Snapshot Manifest Verification (M43)

The offline IANA registry audit can optionally verify baseline and current CSV snapshots against separate local JSON manifests, or create deterministic manifests from the exact single-read snapshot metadata with `--write-baseline-manifest` and `--write-current-manifest`. Version 1 manifests bind the registry family, exact-byte SHA-256 digest, and byte length; verification fails closed on malformed, unsupported, mismatched, or structurally ambiguous manifests. Manifest output creation refuses to overwrite existing files. Manifest verification is optional for backward compatibility and does not establish publisher authenticity. It performs no network access and does not change runtime address policy. See [M43 Registry Manifest Integrity Verification](docs/specifications/m43-registry-manifest-integrity.md).


## M44 — Cross-Language Manifest Compatibility (initial)

The repository now contains a shared version 1 IPv4 manifest golden fixture.
The Python registry audit test verifies that its deterministic writer emits
the exact fixture bytes. This establishes an initial byte-level contract for
future Rust and other language consumers; it does not claim those consumers
are implemented. See [M43/M44 Registry Manifest Specification](docs/specifications/m43-registry-manifest-integrity.md).


## M44 — Rust manifest consumer (initial)

The new `vrtc-manifest` crate provides a provider-neutral Rust implementation of
the version 1 registry snapshot manifest contract. It computes SHA-256 over
caller-supplied snapshot bytes, validates registry family and byte length,
rejects duplicate JSON object members before typed deserialization, and emits
the canonical UTF-8 compact JSON representation with one trailing LF.

The crate is offline and does not acquire snapshots, authenticate publishers,
or change Fetcher/Network Engine policy. Its golden-fixture tests use the
shared IPv4 fixture from `tests/fixtures/registry-manifests/v1/ipv4.json`.


## M44 — Manifest parser negative cases

The Rust manifest consumer now has integration regressions for duplicate JSON
members inside nested objects, escape-equivalent member names, and trailing
data after a JSON document. See [M44 Manifest Parser Negative Cases](docs/specifications/m44-manifest-negative-cases.md).


## M44 — TypeScript manifest consumer

The TypeScript SDK now provides an offline version 1 registry manifest codec.
It creates and verifies manifests from caller-supplied bytes, emits canonical
JSON matching the shared fixture, and rejects duplicate object members before
accepting a manifest. The codec uses Web Crypto SHA-256 and does not fetch
registry data or change retrieval policy. See [M44 TypeScript Manifest Consumer](docs/specifications/m44-typescript-manifest-consumer.md).
