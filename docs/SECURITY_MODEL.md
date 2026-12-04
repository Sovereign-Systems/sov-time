<!--
@version 0.1.0-draft.2
@description Public security model for the currently implemented SOV-TIME foundation and planned trust boundaries.
-->

# SOV-TIME Security Model

SOV-TIME is under active development. Current checks include RustSec advisory review and defensive regression tests for the browser and container.

This document describes the active client application trust boundaries and the scope of its security checks.

The local loopback server and NGINX serve a page shell for known routes and keep absent assets in their own HTTP 404 path. Both use an explicit same-origin content policy and disable MIME sniffing. The optional trace player bounds the displayed window and owns its interval and visibility listener only while playing. It releases both when the document becomes hidden or the player closes. Fullscreen access is limited to the explorer and initiated by a user action. The in-page expanded view handles request timeout. [Deployment candidate verification](HARDENING_VERIFICATION.md)

## Security objectives

The current engineering model protects the following properties at the domain boundary:

- invalid values are rejected through explicit typed results where the current API defines an invariant;
- arithmetic overflow and underflow are reported instead of silently wrapping or saturating;
- capacity and work-budget exhaustion are explicit;
- failed mutable resource transitions preserve their prior observable state;
- materially distinct failures remain distinguishable;
- domain behavior depends on explicit inputs rather than ambient browser, filesystem, network, environment, wall-clock, randomness, telemetry, or persistence state;
- browser and presentation concerns do not become sources of domain truth.

These properties are correctness and containment controls. They are not a claim that the complete product is secure or production-ready.

## Current implemented security-relevant controls

### Positive finite limits

`Limit` rejects zero and stores an exact positive `u32` bound.

A `Limit` is accounting input. Its numeric range is not permission to allocate an equivalent amount of memory or perform an equivalent amount of work.

### Checked abstract time arithmetic

`Instant` and `Duration` use exact abstract `u64` ticks.

Current arithmetic operations use checked addition, subtraction, and multiplication. Representational failure produces a typed `TimeArithmeticError` instead of wraparound, saturation, a magic value, or an analytical verdict.

### Relative-deadline validation

`RelativeDeadline` rejects `Duration::ZERO`.

This scalar owns deadline positivity only. The implemented `TaskParameters` constructor owns the complete periodic-task cross-field relation `C > 0`, `T > 0`, and `C <= D <= T`.

### Periodic task validation

`TaskParameters` rejects zero execution demand, zero period, execution demand greater than the relative deadline, and a relative deadline greater than the period through distinct typed failures. Its fields remain private, so callers cannot construct an invalid task tuple through a public field write.

`TaskSet` adds a bounded borrowed admission boundary over caller-owned task storage:
- concrete count conversion is checked;
- more than 32 tasks returns `TaskSetError::TaskCapacityExceeded`;
- exceeding the explicit caller `Limit` returns `TaskSetError::CapacityExceeded`;
- duplicate semantic identities return `TaskSetError::DuplicateTaskId(id)`;
- rejected construction does not mutate caller storage;
- no task array is copied into an owned dynamic collection.

Duplicate scanning occurs only after the count/conversion/capacity gates. With the owner-bound maximum of 32 tasks, the deterministic prior-pair scan is bounded to at most 496 comparisons.

These properties bound this validation path; they do not establish hardware WCET or a complete denial-of-service proof.

### Capacity-state atomicity

`CapacityState` enforces bounded acquire/release accounting.

- acquiring at capacity returns `CapacityError::Exhausted`;
- releasing at zero returns `CapacityError::ReleaseUnderflow`;
- either failure leaves the used count unchanged.

The state intentionally does not implement `Copy`, `Clone`, or `Default`, avoiding accidental duplication of accounting state through those traits.

### Work-budget atomicity

`Budget` consumes one explicit work unit at a time.

- consumption at zero returns `BudgetError::Exhausted`;
- failed consumption leaves the remaining value unchanged;
- the state intentionally does not implement `Copy`, `Clone`, or `Default`.

A numeric budget is not a hardware WCET claim.

### Typed failure identity

The current public error enums preserve distinct material causes for:

- zero limit construction;
- addition overflow;
- multiplication overflow;
- subtraction underflow;
- capacity exhaustion;
- capacity release underflow;
- budget exhaustion;
- zero relative deadline;
- zero task execution demand;
- zero task period;
- execution demand exceeding deadline;
- deadline exceeding period;
- caller task-set capacity exceeded;
- owner task maximum exceeded;
- checked task-count conversion failure;
- duplicate task identity.

Application or UI layers must not collapse materially different domain failures into a success value or unrelated analytical outcome.

## Trust boundaries

### Domain boundary

The domain layer owns invariant-preserving values and deterministic explicit-input semantics.

It does not own browser APIs, JavaScript values, file I/O, network I/O, environment variables, wall-clock sources, persistence, telemetry, framework state, or UI rendering.

A future higher layer may reject bad data earlier, but that does not replace domain constructors and domain invariants.

### External representation boundary

The contracts layer admits versioned scenarios, unique task IDs, and bounded resources. Application conversion calls the domain constructors so numeric and cross-field invariants remain owned by the domain.

### Browser-effect boundary

The file picker checks the raw file size before reading and the decoder checks the resulting byte length again before UTF-8 parsing. A preview precedes scenario replacement. Failed imports preserve the active scenario. Schema v1 encodes ticks as decimal integers through Rust rather than JavaScript numeric values. The application stores one enumerated visual theme preference; task inputs remain in active page state unless the user downloads a file.

### UI boundary

User-provided values enter text, form controls and validated SVG properties through Dioxus. The download URL contains only a fixed MIME prefix and percent-encoded scenario data. Navigation and external project links use explicit paths. User-facing execution messages retain the analysis and simulation failure categories without displaying backend or process diagnostics.

### Delivery boundary

NGINX serves static files with a same-origin CSP permitting compiled WASM, styles and images. The container runs under a non-root user. The Kubernetes deployment uses a read-only root filesystem, drops Linux capabilities, disables service account token mounting, and defines resource requests and limits.

## Threat classes considered by the architecture

The architecture is designed to address, where the corresponding feature exists:

- malformed or structurally invalid imported data;
- oversized external input;
- arithmetic overflow, underflow, and truncation;
- resource exhaustion;
- partial state mutation on failed operations;
- semantic error/outcome collapse across layers;
- hidden dependency or framework leakage into the domain foundation;
- unbounded analysis or simulation work;
- browser storage corruption or version mismatch;
- unsafe assumptions about host results proving WASM or hardware properties;
- unsupported claims derived from `no_std`, source appearance, or a single successful build.

Some of these are future obligations rather than implemented attack surfaces today.

## Current non-surfaces

Scheduling, input validation, and result rendering run in a static browser client. The current product scope excludes remote data synchronization, privileged server resources, accounts, network APIs, telemetry, and remote error reporting.

## Resource and denial-of-service posture

The owner-bound v0.1 model defines explicit limits for tasks, analysis work, simulation steps, timeline segments, and hosted import size. Those design bounds prevent later implementations from treating work and storage as implicitly unbounded.

The currently implemented public executable resource controls include `Limit`, `CapacityState`, `Budget`, and `TaskSet` admission. `TaskSet` enforces both the explicit caller bound and the owner-bound maximum of 32 tasks before duplicate scanning.

A bounded count does not prove bounded CPU time, stack use, allocation behavior, or hardware WCET. Those properties require separate target-specific evidence.

## Dependency and supply-chain posture

The current `sov-time-domain` manifest has no external crate dependencies.

Dioxus is pinned in the UI and browser entry. The browser adapter directly uses the workspace-locked web-sys version for navigation and theme access. GitHub Actions checks the lockfile with RustSec. The deployment image pins its unprivileged NGINX base by digest.

## Failure safety

For every currently implemented fallible mutable resource transition, failure preserves the observable governed state.

Future stateful layers must retain the same preflight-before-commit discipline where partial effects would otherwise create inconsistent state.

An arithmetic or resource failure must not be converted into a successful scheduling or analytical verdict.

## Verification boundaries

Security-relevant changes should include the applicable negative and boundary tests for the exact revision and target.

Host verification does not prove browser, WASM, hardware timing, or release properties.

No single source scan, lint pass, `no_std` attribute, absence of an obvious allocation container, or successful compilation establishes a global no-heap or security guarantee.

## Vulnerability reporting

For reporting instructions, see the repository [Security policy](../SECURITY.md).

Do not publish credentials, private information, sensitive inputs, or exploit details in a public issue.

## Non-claims

This security model does not claim:

- production readiness;
- security certification;
- safety certification;
- complete attack-surface coverage;
- browser compatibility;
- dependency closure for the future application;
- a global no-heap proof;
- WCET;
- hardware real-time behavior;
- suitability for safety-critical or mission-critical use.

## Related documentation

- [Security policy](../SECURITY.md)
- [API guide](API_GUIDE.md)
- [Testing guide](TESTING.md)
- [Architecture](ARCHITECTURE.md)
- [Design record](DESIGN.md)
- [Memory and resource model](MEMORY_MODEL.md)
- [Error model](ERROR_MODEL.md)
- [Project overview](../README.md)
