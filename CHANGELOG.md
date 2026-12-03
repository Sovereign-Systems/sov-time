<!--
@version 0.1.0-draft.20
@description Chronological record of verified project changes and release status.
-->

# Changelog

This file records project changes. Entries under Unreleased describe development state, not a published release.

## Unreleased

### Browser workbench

- Added a route-aware local startup command with pinned tool checks, artifact integrity checks, automatic repair and configurable loopback port.
- Verified direct URLs, in-site links, reloads, browser history, new-tab navigation, query parameters and trailing slashes for all seven destinations.
- Added a live policy comparison on the homepage, worked EDF, RM and DM examples and three resource-limit or maximum-cardinality workloads.
- Added exact single-tick trace stepping, task timing details, optional fullscreen playback and a results dashboard with coverage, idle ticks and committed segment counts.
- Expanded browser verification to exercise all routes at four widths under both themes.

### Foundation history

- Initial project directory and public GitHub repository.
- Initial reviewed public scaffold published to the `main` branch.
- Public README no longer links to unpublished internal development records.
- Single-branch Git initialization using `main`.
- Workspace directory scaffold separating the domain, application, contracts, browser interoperability, web interface, and web entry point.
- Published root virtual Cargo workspace plus project-local Cargo target output configuration under `.local/target`.
- The initial overview deferred framework selection. The current browser UI uses Dioxus.
- Initial project overview, contribution requirements, and security reporting guidance.
- Selected Rust 1.99.1 and verified rustc, Cargo, rustfmt, Clippy, the host target and `wasm32-unknown-unknown`. The full workspace is now checked in CI.
- Verified Git ignore behavior for project-local build outputs, local session evidence, private source bindings and environment files.
- Rust 2024 parsing and style edition selection in `rustfmt.toml`; TOML syntax verified.
- Explicit Clippy configuration excluding `unwrap` and `expect` exemptions; isolated negative fixtures verified effective `unwrap_used` and `expect_used` rejection, followed by a clean Clippy pass after source restoration.
- Contribution guidance now distinguishes prohibited ordinary panic-shortcut usage from isolated intentionally invalid rejection fixtures used solely to prove checker enforcement.
- Implemented the initial `sov-time-domain` foundation: positive finite limits, exact abstract `Instant`/`Duration` ticks with checked arithmetic, bounded capacity accounting, and monotonic work budgets.
- Added typed boundary failures for zero limits, time arithmetic overflow/underflow, capacity exhaustion/release underflow, and budget exhaustion.
- Added a validated strictly positive `RelativeDeadline` scalar over abstract duration ticks, including zero rejection and boundary/order tests.
- Bound and implemented `TaskId` as an exact fixed-width `u32` semantic identity value with no reserved sentinel, full `0..=u32::MAX` representability, exact equality, and a deliberately minimal public trait/API surface.
- Added validated immutable `TaskParameters` for the v0.1 periodic constrained-deadline relation and a borrowed bounded `TaskSet` with distinct caller-limit, owner-capacity, checked count-conversion, and duplicate-identity failures; the owner task maximum is 32 and duplicate scanning is bounded to at most 496 comparisons.
- Added deterministic crate-private EDF/RM/DM policy identity and canonical ordering comparators with `TaskId` as the final tie-break, without introducing stored priority-rank state.
- Added the caller-borrowed bounded `Job`/`Event`/`ActiveState` simulation foundation with canonical task-owned slots, typed release/execution failures, deterministic event ordering, and one-live-job-per-task coherence.
- Added bounded crate-private EDF, rate-monotonic, and deadline-monotonic selectors over canonical active state; completed jobs are ignored, policy-irrelevant release/storage facts do not become hidden priority, and no duplicate ready queue or task-metadata cache is introduced.
- Revalidated EDF after the canonical active-job coherence correction and verified the RM/DM selectors through test-first RED/GREEN execution, formatting, compilation, Clippy, build, direct integration/lib tests, and `wasm32-unknown-unknown` compilation plus allocator/std IR scanning for their exact source increments.
- Added crate-private canonical exact utilization with bounded fixed-width wide intermediates, typed representational failure, task-order invariant success/failure semantics, and typed analysis-outcome vocabulary that keeps schedulability states distinct from execution/arithmetic failure.
- Added crate-private explicit finite simulation termination values and a bounded caller-owned timeline writer with contiguous half-open intervals, same-state merging, checked indexing, and atomic interval/capacity failure semantics.
- Added the crate-private transactional bounded simulation engine with deterministic EDF/RM/DM dispatch, fixed-size prepared-release state, precommit failure atomicity, explicit step/timeline termination, exact horizon/deadline endpoint handling, permutation/repeatability checks, and host/WASM verification for the published increment.
- Verified the implemented domain increments with host formatting/check/build/Clippy, direct integration-test execution, and direct `wasm32-unknown-unknown` compilation plus allocator/std reachability scanning for the exact verified source snapshots.
- Clarified the public contribution workflow so external fork/pull-request participation is distinct from the canonical owner's single-root, `main`-only local engineering policy.
- Updated the public security policy to describe the implemented bounded domain foundation accurately without implying an established global no-heap, WCET, or target-security guarantee.
- Added `Debug`, `Eq`, and `PartialEq` to the existing public domain error enums while deliberately avoiding `Copy`/`Clone`, new failure variants, or conversion APIs.
- Added a compiler- and Clippy-verified README example for the currently implemented domain foundation, plus explicit pre-release API stability and documentation links.
- Added a public API guide for the currently implemented domain foundation, with exact type/error coverage, failure semantics, a verified foundation walkthrough, explicit future-API exclusions, and the current staged-workspace limitation.
- Added a public testing guide that documents the current domain test surface, evidence layers, target-specific boundaries, TDD expectations, contribution evidence, and the current public reproducibility limitation without implying a release pipeline.
- Added a public security model that separates implemented domain controls from future trust boundaries, documents failure/resource/dependency posture, and makes current non-surfaces and assurance limitations explicit.
- Added a reproducibility guide that distinguishes deterministic domain semantics and scoped verification evidence from the not-yet-established complete reproducible build, including the current lockfile/workspace/dependency limitations.

- MIT License selected under delegated owner authority and written to `LICENSE`; the published root Cargo workspace metadata declares `license = "MIT"` consistently.

### Pending

- Populate and review member manifests, generate `Cargo.lock` with Cargo, and verify the complete host/WASM dependency, feature, and build graphs.
- Complete fixed-priority response-time analysis, constrained-deadline EDF demand-bound analysis, application/contracts layers, and the hosted web application.
- Release preparation after implementation, complete verification, and applicable lifecycle gates.

No versioned software release has been published.
