<!--
@version 0.1.0-draft.5
@description Public testing and verification guide for the current SOV-TIME development state.
-->

# SOV-TIME Testing Guide

SOV-TIME uses verification evidence that is scoped to the exact component, source snapshot, target, and claim being evaluated. A passing check in one context is not treated as proof for a different target or for the complete repository.

The six-member workspace has native verification and browser-target validation. The relevant GitHub Actions run records each tested build and delivery target.

## Toolchain

The repository selects Rust `1.99.1` in `rust-toolchain.toml`.

A contribution should use the repository-selected toolchain unless a separately reviewed change intentionally updates that binding.

## Current public test surface

The implemented domain foundation currently has public integration coverage for:

- positive `Limit` construction and zero rejection;
- minimum and maximum `u32` limit values;
- zero and maximum abstract time values;
- checked time addition, subtraction, multiplication, and duration-since behavior;
- exact overflow and underflow error classification;
- unsigned tick ordering and repeatability;
- capacity acquisition, exhaustion, release, release underflow, and state preservation on failure;
- monotonic budget consumption, exhaustion, deterministic repetition, and state preservation on failure;
- `RelativeDeadline` zero rejection, one-tick acceptance, maximum-tick acceptance, and ordering;
- `TaskId` exact `u32` round-trip at `0` and `u32::MAX`, exact equality, and its minimal public value-trait surface;
- `TaskParameters` exact field preservation, zero execution/period rejection, distinct `C > D` / `D > T` failures, and accepted `C = D` / `D = T` boundaries;
- `TaskSet` empty-set admission, explicit caller-limit enforcement, duplicate-identity rejection with caller-slice preservation, read-only borrowed iteration, permutation-preserved validity, owner maximum 32 acceptance, and 33-task hard-cap rejection before duplicate semantics;
- 64-bit host unit coverage for the first concrete count above the `u32` task-count domain (`4,294,967,296`) returning `IndexConversionFailure` through the private checked-count boundary;
- public error `Debug`/equality trait availability;
- preservation of distinct error-variant identity.

The crate-private scheduler/simulation foundation additionally has focused unit and compile-time verification for:

- canonical EDF/RM/DM ordering and `TaskId` tie-breaking;
- bounded EDF, RM, and DM active-job selection;
- exclusion of completed jobs from selector results;
- admission-order and task-storage permutation invariance for fixed-priority selectors;
- caller-borrowed `ActiveState` scratch capacity, canonical task/job coherence, duplicate/unknown release behavior, execution failure atomicity, and one-live-job-per-task semantics;
- canonical exact utilization, including reduced-rational boundaries, wide-intermediate arithmetic, task-order invariance, out-of-representation typed failure, and exact comparison with one processor unit;
- typed analysis-outcome variant separation for schedulable, unschedulable, unsupported-model, and inconclusive states;
- explicit finite simulation termination payloads and bounded timeline-writer behavior, including contiguous half-open segments, same-state merging, capacity bounds, checked indexing, and failure atomicity;
- transactional bounded simulation-engine traces across EDF/RM/DM, exact deadline/horizon endpoints, budget and timeline-capacity termination, release-arithmetic failure atomicity, 32-task synchronous release bounds, repeatability, and task-storage permutation invariance;
- deterministic event ordering and target-specific host/WASM compilation for the exact verified increments.

The current tracked integration test root is:

`crates/domain/tests/integration_tests.rs`

Native tests cover reference analysis, exact witnesses, budget boundaries, and finite simulation. Public API tests exercise policy analysis and committed timeline output. Browser-side unit tests verify example outcomes, exact integer editing beyond JavaScript's safe integer range, and time-axis scaling. Chromium verifies routes, reload, history, themes, import/export, field validation, policy comparison, keyboard interactions, chart paging and zoom, and checks for page overflow at 360, 768, 1280 and 1920 pixels. It also exercises maximum-cardinality and maximum-budget cases.

The browser suite checks 105 consecutive client-side route transitions in one
document and asserts stable application, header, footer and theme identity.
Separate checks exercise direct entry and refresh, native modified clicks,
supported fragments, startup failures, and release of the playback interval
and visibility listener on route exit.

In a 100-transition loopback run on headless Chromium 156 (Linux, AMD EPYC
9V74, three logical CPUs, 1280 × 900, GPU acceleration and back-forward cache
disabled), the route DOM became ready in a median of 11.2 ms and P95 of
19.3 ms. The same test on baseline `d3786ef` measured 131.7 ms and 145.6 ms.
The corrected run recorded zero document reloads and zero repeated startup
shells. These figures describe the measured browser and machine.

The loopback startup test exercises a deep link, a reused distribution, a port conflict, clean shutdown and repair of a deliberately corrupted local artifact. It runs via <code>node --test scripts/start-web.test.mjs</code> after tool setup. The browser suite middle-clicks every product destination, checks Back and Forward navigation, and verifies status and MIME behavior for missing assets. It also exercises the live demonstration and exact forward/backward stepping, including timestamps above JavaScript's safe integer limit. [Final candidate verification](FINAL_CANDIDATE.md)

For the published D16 qualification snapshot, the owner-controlled verification executed 98 crate unit tests and 38 integration tests with zero failures, alongside formatting, compilation, Clippy, build, and direct `wasm32-unknown-unknown` compilation plus allocator/std IR scanning for the exact verified increment.

## Verification layers

For an applicable Rust change, verification is separated into distinct layers.

### Formatting

Source formatting is checked independently. A formatting pass establishes formatting conformity only; it does not establish compilation, behavior, target closure, or release readiness.

### Compilation

Compiler checks establish that the selected source and configuration compile in the checked context. Compilation alone does not establish that required tests executed or that another target also builds.

### Clippy

Applicable Clippy policy is checked separately. The current workspace policy denies ordinary uses of `unwrap`, `expect`, `panic`, `todo`, `unimplemented`, `dbg!`, unchecked arithmetic side effects, and dynamic indexing/slicing through the configured lint set.

A lint pass is not a substitute for behavioral tests.

### Behavioral tests

Tests are expected to assert exact observable behavior, including negative paths and boundary conditions where the contract requires them.

For mutable resource accounting, failure-path tests must verify that failed transitions preserve the observable state.

For checked arithmetic, tests must distinguish the applicable overflow or underflow cause rather than accepting any generic failure.

### Target-specific verification

Host success is not automatically target success.

The implemented domain increments have also been checked against `wasm32-unknown-unknown` in the owner-controlled engineering workflow. Those checks are scoped to the exact verified source snapshots and do not establish a permanent global target guarantee for future revisions.

### Structural and claim checks

Verification also includes source-structure and claim review where applicable, such as:

- no `mod.rs` introduction;
- no ordinary `unsafe` introduction into the current foundation;
- no hidden panic-shortcut replacement for typed failure;
- no accidental expansion of public API traits or conversions;
- no claim of no-heap, WCET, real-time execution, or release readiness from source syntax alone.

## Test-driven behavioral changes

Behavioral changes should begin with a discriminating test or equivalent oracle whenever feasible.

A valid correction cycle should show:

1. the intended requirement and observable failure;
2. a failing test or compile-time oracle for the missing or incorrect behavior;
3. the smallest cohesive implementation change;
4. a passing re-run of the relevant checks;
5. regression coverage for the corrected behavior.

A test that accepts both success and failure does not establish the required behavior.

## Running browser and delivery checks

```sh
cargo test --locked --workspace
cargo clippy --locked --target wasm32-unknown-unknown -p sov-time-web -- -D warnings
node scripts/web-dist.mjs build --development
bash scripts/acquire-axe.sh .local/verified-tools/axe
export SOV_TIME_AXE=.local/verified-tools/axe/axe.min.js
export SOV_TIME_AXE_VERSION=4.11.1
export SOV_TIME_AXE_SHA256=7dbfabdfc6062936d79c873ddbb5f811a1219fca3928bd8cc9dd81f1e65f4720
SOV_TIME_A11Y_RESULTS=.local/evidence/a11y-preview node scripts/smoke-web.mjs
node scripts/web-dist.mjs export --development
docker build -t sov-time:local .local/release-export
SOV_TIME_A11Y_RESULTS=.local/evidence/a11y-container scripts/smoke-container.sh sov-time:local
```

Use `CHROMIUM` to select the Chromium executable. Axe-core is required. Use a new result directory for each run. The gate checks
the exact 24-state label set and retains raw rule results and a coverage summary.
Manual findings remain listed as incomplete until their evidence is resolved. Use `SOV_TIME_SCREENSHOTS` to write browser captures to a chosen directory. CI renders and checks the Kubernetes configuration and exercises the browser through a temporary cluster service.

## Contribution evidence

For a pull request or other contribution, report:

- the exact files and behavior changed;
- the Rust toolchain used;
- the target and relevant feature set;
- formatter/compiler/lint/test commands actually executed;
- test counts or otherwise sufficient evidence that required cases ran;
- negative and boundary cases exercised;
- any skipped, blocked, or not-applicable verification;
- any claim that remains intentionally unproven.

Do not report a check as passed unless it was actually executed and its result was inspected.

## What a PASS does not mean

No individual formatting, compiler, lint, test, host, or WASM result establishes all of the following:

- complete repository conformance;
- production readiness;
- a versioned release;
- hardware real-time behavior;
- WCET;
- safety certification;
- security certification;
- a global no-heap proof.

Those require their own applicable evidence.

## Related documentation

- [API guide](API_GUIDE.md)
- [Reproducibility](REPRODUCIBILITY.md)
- [Contributing](../CONTRIBUTING.md)
- [Project overview](../README.md)
- [Architecture](ARCHITECTURE.md)
- [Mathematical model](MATHEMATICAL_MODEL.md)
- [Memory and resource model](MEMORY_MODEL.md)
- [Error model](ERROR_MODEL.md)
- [Security policy](../SECURITY.md)
