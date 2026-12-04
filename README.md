<!--
@version 0.1.0-draft.17
@description Public project overview, implemented foundation, architecture, model, roadmap, and verification boundaries.
-->

# SOV-TIME

![SOV-TIME project banner with the original stepped timeline mark](apps/web/static/brand/banner.svg)

[![Verify and package](https://github.com/Sovereign-Systems/sov-time/actions/workflows/verify.yml/badge.svg)](https://github.com/Sovereign-Systems/sov-time/actions/workflows/verify.yml)

**Analyze, simulate, and compare periodic real-time workloads in the browser.**

SOV-TIME is an engineering workbench for embedded systems engineers, researchers, and students. Its deterministic Rust domain supports EDF, RM, and DM on one preemptive processor. A Dioxus and WebAssembly interface exposes exact analysis witnesses, a finite trace, and versioned scenario files.

- Edit up to 32 tasks with exact decimal ticks and explicit proof, step, and timeline limits.
- Compare EDF, RM, and DM on identical task sets and resource settings.
- Inspect mathematical witnesses, finite simulation coverage, idle time and the exact timeline.
- Replay the committed trace in an optional single-processor 3D explorer with exact tick seeking.
- Run the homepage demonstration and inspect the processor illustration and software boundaries interactively.
- Load reference scenarios with independently calculated expected results.

[![Workbench with a task editor, policy comparison, and interactive processor timeline](docs/assets/workbench.webp)](docs/PRODUCT_EXPERIENCE.md)

[3D homepage](docs/assets/3d-home.webp) · [3D scheduling explorer](docs/assets/3d-workbench.webp) · [10-second browser demonstration](docs/assets/sov-time-3d-demo.mp4) · [Mobile screenshot](docs/assets/workbench-mobile.webp)

[Engineering case study](docs/ENGINEERING_CASE_STUDY.md) · [Delivery candidate verification](docs/FINAL_CANDIDATE.md)

## Quick start

From the repository root, with Node.js 24 and the pinned Rust toolchain:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked --version 0.2.130 --bin wasm-bindgen wasm-bindgen-cli
bash scripts/start-web.sh
```

Open [the local product site](http://127.0.0.1:3000/), then choose **Launch Workbench**. Try **Same workload, different priorities** in the example picker and use **Compare EDF / RM / DM**. Build and serving instructions for Docker and Kubernetes are in the [deployment guide](docs/DEPLOYMENT.md).

**Status:** development candidate. The supported model is independent synchronous periodic tasks, abstract integer ticks, and constrained deadlines. The public API remains pre-release. Current validation covers the tested software configurations and applies to the exact revision documented in CI.

## What is implemented now

The current `sov-time-domain` foundation includes:

- `Limit`: a validated strictly positive `u32` finite bound.
- `Instant`: exact abstract `u64` scheduling ticks with checked addition/subtraction and duration calculation.
- `Duration`: exact abstract `u64` ticks with checked addition, subtraction, and multiplication.
- `TimeArithmeticError`: distinct addition-overflow, multiplication-overflow, and subtraction-underflow failures.
- `CapacityState`: bounded acquire/release accounting with atomic failure semantics.
- `Budget`: monotonic bounded work accounting with explicit exhaustion.
- `RelativeDeadline`: a strictly positive wrapper over abstract `Duration`, with typed zero rejection and exact duration ordering.
- `TaskId`: stable semantic task identity with owner-bound fixed-width `u32` backing, exact full-domain round-trip, and no reserved sentinel value.
- `TaskParameters`: immutable validated periodic-task tuples enforcing `C > 0`, `T > 0`, and `C <= D <= T` with distinct typed failures.
- `TaskSet<'a>`: bounded immutable borrowed task-set views enforcing the explicit caller `Limit`, the owner-bound maximum of 32 tasks, and unique `TaskId` values without copying the caller slice.
- deterministic scheduling-policy vocabulary for **EDF**, **RM**, and **DM**, each using `TaskId` only as the final deterministic tie-break.
- crate-private bounded **EDF**, **RM**, and **DM** selectors over canonical simulation-owned active jobs, with completed jobs excluded and no duplicate ready queue or stored priority-rank state.
- a caller-borrowed bounded simulation foundation with canonical `TaskParameters`/`Job` slot mapping, typed release/execution failures, deterministic event ordering, and one live job per admitted task.
- crate-private exact utilization using canonical reduced rational values, bounded fixed-width intermediate arithmetic, and typed representational failure without floating point or heap allocation.
- typed analysis outcomes that keep schedulable, unschedulable, unsupported-model, and inconclusive states distinct without treating arithmetic/execution failure as an analysis outcome.
- finite simulation termination values for completed horizon, first deadline miss, step-budget exhaustion, and timeline-capacity exhaustion.
- a crate-private bounded caller-owned timeline writer for nonempty contiguous half-open processor-state segments, including same-state merging and atomic capacity/interval failure semantics.
- a crate-private transactional bounded simulation engine that derives periodic releases, consumes the existing EDF/RM/DM selectors, preflights fallible transition work before caller-observable commit, enforces explicit semantic-step/timeline bounds, and preserves horizon/deadline endpoint semantics.
- public zero-payload domain error enums support `Debug` and equality comparison without adding `Copy`/`Clone` commitments.
- `#![no_std]` domain source with no external crate dependencies in the current foundation manifest.
- typed failure paths with no ordinary `unwrap()`, `expect()`, panic fallback, wrapping arithmetic, saturation, or magic sentinels.

The implemented foundation has been exercised through host formatting, compilation, build, Clippy checks, direct integration-test execution, and direct `wasm32-unknown-unknown` compilation for the exact implemented source increments. These checks do **not** establish a complete workspace release or a global no-heap/WCET guarantee.

## Current foundation example

This example introduces the foundation API for exact tick arithmetic and resource accounting.

```rust
use sov_time_domain::{Budget, CapacityState, Duration, Instant, Limit, RelativeDeadline};

fn main() {
    let Ok(capacity_limit) = Limit::new(2) else {
        return;
    };
    let mut capacity = CapacityState::new(capacity_limit);
    if capacity.try_acquire_one().is_err() {
        return;
    }

    let Ok(budget_limit) = Limit::new(3) else {
        return;
    };
    let mut budget = Budget::new(budget_limit);
    if budget.try_consume_one().is_err() {
        return;
    }

    let execution_window = Duration::from_ticks(20);
    let Ok(deadline) = RelativeDeadline::new(execution_window) else {
        return;
    };

    let release = Instant::from_ticks(5);
    let Ok(absolute_deadline) = release.checked_add(deadline.duration()) else {
        return;
    };

    if absolute_deadline.ticks() != 25 {
        return;
    }

    let _resource_state = (capacity.used(), budget.remaining());
}
```

The example uses abstract ticks only. It does not attach seconds, milliseconds, wall-clock time, or hardware timing semantics to the domain values.

## Validated periodic task example

This example exercises the bounded task-value API only. It does not schedule, analyze, or simulate the task set.

```rust
use sov_time_domain::{Duration, Limit, RelativeDeadline, TaskId, TaskParameters, TaskSet};

fn main() {
    let Ok(deadline) = RelativeDeadline::new(Duration::from_ticks(4)) else {
        return;
    };

    let Ok(task) = TaskParameters::new(
        TaskId::from_raw(7),
        Duration::from_ticks(2),
        Duration::from_ticks(5),
        deadline,
    ) else {
        return;
    };

    let tasks = [task];

    let Ok(task_limit) = Limit::new(1) else {
        return;
    };

    let Ok(task_set) = TaskSet::new(&tasks, task_limit) else {
        return;
    };

    let _validated_tasks = task_set.tasks();
}
```

The task set borrows the caller-owned task array. The owner-bound v0.1 task maximum is 32. The public `analyze` operation accepts this task set, an EDF/RM/DM policy, and a caller-supplied proof budget.

## Target model: v0.1

The initial mathematical model is deliberately narrow and explicit:

- one preemptive uniprocessor;
- independent periodic tasks;
- first release at tick `0`;
- abstract nonnegative integer ticks;
- constrained deadlines with `C <= D <= T`;
- no release offsets or jitter;
- no blocking or suspension;
- no precedence constraints;
- no multiprocessor or parallel execution;
- no modeled context-switch overhead;
- no wall-clock, timezone, or physical-unit conversion inside the domain model.

The v0.1 scheduling policy set is:

- **EDF** — Earliest Deadline First;
- **RM** — Rate Monotonic;
- **DM** — Deadline Monotonic.

Schedulability analysis and simulation remain distinct: a simulation trace is never treated as a general mathematical proof of schedulability.

## Design principles

SOV-TIME is being built around a small set of non-negotiable engineering properties:

1. **Deterministic semantics** — equivalent explicit inputs must not depend on ambient clock, randomness, filesystem state, network state, or browser state.
2. **Checked arithmetic** — representational failure is explicit and typed; arithmetic does not silently wrap, saturate, clamp, or invent a fallback value.
3. **Bounded work and state** — task counts, proof work, simulation steps, timeline output, and import size are governed by explicit finite limits.
4. **Failure preservation** — invalid input, arithmetic failure, resource exhaustion, unsupported models, inconclusive analysis, and proven unschedulability remain semantically distinct.
5. **Layer separation** — browser/UI effects do not leak into the pure scheduling domain.
6. **Private-by-default APIs** — public surface is introduced only for an identified consumer contract.
7. **Target-specific evidence** — host success is not substituted for browser/WASM, resource, timing, or release evidence.

## Architecture

Dependency direction below is **consumer → dependency**:

```text
crates/application      -> crates/domain
crates/application      -> crates/contracts
crates/browser_interop  -> crates/contracts
crates/web_ui           -> crates/application
crates/web_ui           -> crates/contracts
crates/web_ui           -> crates/browser_interop
apps/web                -> crates/web_ui
```

| Component | Responsibility |
| --- | --- |
| `crates/domain` | Pure domain values, invariants, scheduling, analysis, and bounded simulation |
| `crates/contracts` | Versioned bounded external/import/export representations |
| `crates/application` | Use-case orchestration and conversion between contracts and domain values |
| `crates/browser_interop` | Browser-specific file/input/output effects |
| `crates/web_ui` | Browser presentation, routing, and interaction state |
| `apps/web` | Web application entry/composition |

Dioxus is scoped to the browser UI and web entry. The static client runs the scheduling workflow in WebAssembly and uses same-origin assets.

## Resource profile

The current v0.1 working model binds these project-level limits:

| Resource | Bound |
| --- | ---: |
| Tasks | 32 |
| Ready jobs | 32 |
| Active jobs | 32 |
| Timeline segments | 16,384 |
| Analysis work units | 1,048,576 |
| Simulation semantic steps | 65,536 |
| Hosted import tasks | 32 |
| Hosted import bytes | 65,536 |

These are semantic/resource bounds. They are **not** hardware timing or WCET measurements.

## Repository layout

```text
apps/web/                   Browser application entry point
crates/domain/              Pure scheduling-domain foundation
crates/application/         Use-case orchestration
crates/contracts/           Versioned external contracts
crates/browser_interop/     Browser effect boundary
crates/web_ui/              Browser presentation
docs/                       Architecture, model, error and verification records
governance/                 Project-bound engineering/verification records
```

## Current development roadmap

The implementation sequence is dependency-driven:

- [x] validated finite limit foundation;
- [x] abstract checked time primitives;
- [x] bounded capacity and work-budget state;
- [x] positive relative-deadline scalar;
- [x] stable task identity;
- [x] validated periodic task parameters and bounded task sets;
- [x] deterministic EDF / RM / DM policy ordering vocabulary;
- [x] bounded EDF / RM / DM active-job selectors;
- [x] bounded caller-borrowed `Job` / event / `ActiveState` simulation foundation;
- [x] crate-private exact utilization and typed analysis-outcome foundation;
- [x] fixed-priority response-time analysis;
- [x] constrained-deadline EDF demand-bound analysis;
- [x] explicit finite simulation termination values and bounded caller-owned timeline writing;
- [x] deterministic bounded simulation engine;
- [x] application and versioned contract layers;
- [x] browser interop and Rust/WASM UI;
- [x] end-to-end verification through the container and a temporary Kubernetes cluster;
- [ ] first versioned production release.

`TaskId` is now owner-bound to fixed-width `u32`. Its numeric value is identity only; it does not itself encode scheduling priority.

## Toolchain and verification

- Rust: **1.99.1**
- Edition: **2024**
- Primary browser target: `wasm32-unknown-unknown`
- Workspace lint policy forbids unsafe code and denies `unwrap`, `expect`, `panic`, `todo`, `unimplemented`, unchecked arithmetic-side-effect patterns, and unchecked indexing/slicing patterns in governed first-party code.

Run `cargo test --locked --workspace` for the native suite. GitHub Actions also checks formatting, Clippy, RustSec advisories, rustdoc, the browser WASM build, Chromium workflows, and container and Kubernetes delivery.

## Documentation

See [Build and deploy the browser workbench](docs/DEPLOYMENT.md) for the runnable browser build, container, and Kubernetes deployment.

- [API guide](docs/API_GUIDE.md)
- [Testing guide](docs/TESTING.md)
- [Reproducibility](docs/REPRODUCIBILITY.md)
- [Architecture](docs/ARCHITECTURE.md)
- [3D experience and browser verification](docs/3D_EXPERIENCE.md)
- [Product walkthrough](docs/PRODUCT_EXPERIENCE.md)
- [Final candidate verification and performance](docs/FINAL_CANDIDATE.md)
- [Project presentation drafts](docs/PROJECT_PRESENTATION.md)
- [Design record](docs/DESIGN.md)
- [Mathematical model](docs/MATHEMATICAL_MODEL.md)
- [Memory and resource model](docs/MEMORY_MODEL.md)
- [Error model](docs/ERROR_MODEL.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Security model](docs/SECURITY_MODEL.md)
- [Changelog](CHANGELOG.md)

## Important limitations

SOV-TIME models and analyzes scheduling semantics. It does not measure execution time on your hardware, prove WCET from source code, certify a system as safe, or establish that an arbitrary real system satisfies the model assumptions.

Any future production claim must be tied to the exact source revision, target, dependency graph, configuration, mathematical assumptions, and verification evidence that support it.

## License

Licensed under the [MIT License](LICENSE).
