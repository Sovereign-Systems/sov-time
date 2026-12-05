# SOV-TIME Architecture

STATUS := ACTIVE_DEVELOPMENT_ARCHITECTURE_RECORD
TARGET := docs/ARCHITECTURE.md
PROJECT := SOV-TIME
PUBLIC_RECONCILIATION_DATE := 2026-11-29

## 1. Purpose

Define the component ownership graph, permitted dependency direction, build-world boundaries, trust boundaries, and non-claims for SOV-TIME as implementation advances.

The domain exposes bounded fixed-priority and EDF proofs and deterministic simulation. The contracts and application layers admit typed inputs and invoke the domain through its public facade. The browser adapter handles versioned scenario files, and the Dioxus workbench renders analysis and simulation results in the browser. Release qualification and global no-heap and WCET claims require separate evidence.

## 2. Current physical workspace

The root Cargo workspace declares six project members:

- crates/domain
- crates/application
- crates/contracts
- crates/browser_interop
- crates/web_ui
- apps/web

The architecture maps each physical member to one logical semantic owner. Path names are not themselves evidence of ownership; later source and manifest verification must reconcile actual syntax, effects, dependencies, features, and public APIs with these bindings.

## 3. Logical components

### SOV_TIME_DOMAIN

Path: crates/domain

Owner: PURE_DOMAIN_SEMANTICS

Responsibilities:
- validated scheduling-domain values and invariants;
- deterministic scheduling analysis;
- bounded deterministic simulation;
- typed domain outcomes and typed domain failures.

Boundary:
- no browser, DOM, JavaScript, filesystem, network, environment, wall-clock, randomness, telemetry, persistence, framework, or presentation responsibility;
- no dependency on any other SOV-TIME component in the initial architecture;
- production profile is a strict no_std/no_alloc/no-heap candidate only. The claim is not considered proven until the exact production dependency/unit graph, target build, resolved calls, native inputs, allocator state, and image evidence establish it.

### SOV_TIME_CONTRACTS

Path: crates/contracts

Owner: VERSIONED_BOUNDED_CONTRACT_TYPES

Responsibilities:
- bounded external/import/export representations;
- schema and version validity;
- transport-facing structural validation.

Boundary:
- no scheduling theorem or scheduling algorithm ownership;
- no browser handle or framework type ownership;
- no dependency on DOMAIN in the initial architecture;
- conversion from validated contract data into domain values is owned by APPLICATION, while DOMAIN constructors remain the final invariant boundary.

### SOV_TIME_APPLICATION

Path: crates/application

Owner: USE_CASE_ORCHESTRATION

Responsibilities:
- use-case orchestration;
- conversion from validated contract data to domain values;
- invocation of domain operations;
- mapping typed domain results to application-level results.

Allowed project dependencies:
- SOV_TIME_DOMAIN
- SOV_TIME_CONTRACTS

Boundary:
- no browser/DOM/JavaScript/framework/database vendor ownership;
- no replacement of domain invariants with presentation or transport validation.

### SOV_TIME_BROWSER_INTEROP

Path: crates/browser_interop

Owner: TYPED_BROWSER_INTEROP

Responsibilities:
- bounded browser file acquisition and export effects;
- browser storage only if separately admitted;
- browser/JavaScript interop necessary for approved client functionality;
- scoped browser playback timing with cancellation on drop and updates suspended in hidden documents;
- conversion between browser effects and validated bounded contract representations.

Allowed project dependency:
- SOV_TIME_CONTRACTS

Boundary:
- no direct scheduling/domain algorithm ownership;
- no reinterpretation of invalid contracts as valid;
- no direct dependency on DOMAIN or APPLICATION in the initial architecture.

### SOV_TIME_WEB_UI

Path: crates/web_ui

Owner: CLIENT_RENDERING_ROUTING_STATE

Responsibilities:
- rendering;
- navigation/routing;
- client interaction state;
- presentation mapping;
- a bounded spatial projector and playback controls over committed application reports;
- user-visible distinction among typed outcomes, failures, unsupported results, and inconclusive results.

Allowed project dependencies:
- SOV_TIME_APPLICATION
- SOV_TIME_CONTRACTS
- SOV_TIME_BROWSER_INTEROP

Boundary:
- presentation/framework types stop here and do not leak inward;
- UI is not a security or domain source of truth;
- no server authority, persistence authority, or domain algorithm ownership.

The workbench 3D explorer maps a committed `SimulationReport` to a paged single-processor scene. It retains exact integer ticks for selection and playback. Camera coordinates and lighting belong to presentation, with floating point confined to the visual projection. [3D experience](3D_EXPERIENCE.md)

### SOV_TIME_WEB_ENTRY

Path: apps/web

Owner: APPLICATION_ENTRY_COMPOSITION

Responsibilities:
- compose and launch the approved browser application;
- bind only the minimum qualified runtime/framework entry requirements.

Allowed project dependency:
- SOV_TIME_WEB_UI

Boundary:
- no direct business/domain algorithm ownership;
- direct dependencies on DOMAIN, APPLICATION, or BROWSER_INTEROP are denied by default unless a later architecture revision proves an explicit need and updates the component graph before implementation.

## 4. Dependency DAG

Initial permitted project dependency graph:

    SOV_TIME_DOMAIN  --------------------                                           > SOV_TIME_APPLICATION --    SOV_TIME_CONTRACTS ------------------/                        |
             |                                                     |
             +--> SOV_TIME_BROWSER_INTEROP ------------------------+--> SOV_TIME_WEB_UI --> SOV_TIME_WEB_ENTRY
             |                                                     |
             +-----------------------------------------------------+

Equivalent package edges:

- domain -> none
- contracts -> none
- application -> domain + contracts
- browser_interop -> contracts
- web_ui -> application + contracts + browser_interop
- web entry -> web_ui

The graph must remain acyclic. Any undeclared, reverse, or newly introduced edge requires architecture review before implementation commitment.

## 5. Prohibited dependency leakage

The following are prohibited by default:

- DOMAIN depending on contracts/application/browser/UI/entry/framework code;
- CONTRACTS depending on application/browser/UI/entry/framework code;
- APPLICATION depending on browser/UI/entry/framework vendor types;
- BROWSER_INTEROP depending directly on DOMAIN or APPLICATION;
- any lower layer depending on WEB_UI or WEB_ENTRY;
- Dioxus, wasm-bindgen, web-sys, DOM, or browser-only types entering DOMAIN, CONTRACTS, or APPLICATION without a separately reviewed boundary revision.

## 6. Build-world boundaries

### DOMAIN_FOUNDATION

Component: SOV_TIME_DOMAIN

Candidate profile: strict foundation profile.

Properties:
- deterministic explicit-input semantics;
- no runtime external effects;
- no browser/framework dependency;
- no_std/no_alloc/no-heap is a verification target, not a source-text assumption.

### HOST_TEST

Purpose: host-only evidence overlay.

Properties:
- may provide test-only capabilities when separately reviewed;
- must have zero production reachability;
- host success never substitutes for target-specific evidence.

### WEB_CLIENT_WASM

Components:
- CONTRACTS
- APPLICATION
- BROWSER_INTEROP
- WEB_UI
- WEB_ENTRY
- DOMAIN as an inward dependency of APPLICATION where the actual graph requires it.

Initial product candidate:
- browser client only;
- CSR/client execution candidate;
- no SSR/hydration requirement;
- no server executable;
- no server functions;
- no backend API;
- no database;
- no authentication/authorization subsystem because no privileged remote server resource is currently part of the candidate product.

These are architecture candidates, not permanent claims. If product requirements introduce server-side authority, persistence, SSR/hydration, or network APIs, F01 must be revised before those capabilities are implemented.

### Fullstack/WASM execution profile

The initial product uses the Fullstack/WASM 1.1.0 primary profile
`BROWSER_WASM_CLIENT_CSR_NO_EXPLICIT_API`. Its requirements are a browser UI
and a client runtime. SSR, hydration, native desktop or mobile UI, a separate
backend API, a backend-only service, a library-only product, and server
rendering are outside the current product requirements. This requirement
vector matches exactly one profile.

The production runtime build world is `CLIENT_BROWSER_WASM`, with CSR and no
secondary runtime build worlds. Host checks, tests and tooling run in the
verification environment. Delivery hosts serve static artifacts and perform
no scheduling or application computation. The five verification tuples in
the build matrix remain separately subject to target-specific checks.

## 7. Framework boundary

The public project direction plans a Rust/WASM browser interface. The current Fullstack/WASM primary profile is `BROWSER_WASM_CLIENT_CSR_NO_EXPLICIT_API`. The browser client uses Dioxus 0.7.10 with minimal UI features and WASM-only launch features. The version and dependency tree are recorded in Cargo.lock.

Architecture does not make a framework version or framework choice normative.

The implemented framework and lockfile do not themselves establish completed framework admission. Qualification still requires current evidence for requirement fit, exact version/pin, rendering model, interop model, maintenance posture, security/advisory state, supply-chain profile, performance/bundle budget, and migration cost.

The current dependency boundary confines Dioxus to the UI and browser entry packages. DOMAIN, CONTRACTS, and APPLICATION remain free of framework dependencies. Historical F07 planning statements about unmodified manifests do not describe the implemented candidate. Current qualification status must come from exact scoped evidence; this architecture description grants no admission or approval.

## 8. Trust-boundary data flow

Candidate flow:

UNTRUSTED_BROWSER_INPUT
  -> BROWSER_INTEROP_ACQUISITION
  -> VERSIONED_BOUNDED_CONTRACT_VALIDATION
  -> APPLICATION_USE_CASE_VALIDATION_AND_CONVERSION
  -> DOMAIN_VALUE_CONSTRUCTION
  -> PURE_DOMAIN_ANALYSIS_OR_SIMULATION
  -> APPLICATION_RESULT_MAPPING
  -> PRESENTATION_VIEW_MODEL_OR_VERSIONED_EXPORT_CONTRACT
  -> BROWSER_RENDER_OR_EXPLICIT_EXPORT_EFFECT

Rules:
- UI form values, imported files, and browser storage content are untrusted inputs.
- raw bytes/text are size-bounded before expensive parse or validation work;
- browser/JS values do not enter DOMAIN;
- contract validation does not substitute for domain invariant enforcement;
- domain output remains typed and presentation-neutral;
- no implicit cloud fallback, telemetry, remote error reporting, or network synchronization is part of the core path.

## 9. Failure direction

- Browser/file acquisition failure -> browser/application failure; zero domain mutation.
- Contract parse/schema/version failure -> rejected before domain conversion.
- Domain invariant/arithmetic/capacity failure -> preserve exact typed failure; UI may not coerce it to success.
- Unsupported or inconclusive analysis -> distinct from unschedulable.
- Export failure -> does not change an already computed analytical result.

## Client navigation

Dioxus renders a persistent shell and the currently selected route content.
The browser adapter owns one delegated click listener and one `popstate`
listener. It uses the browser History API for ordinary same-origin anchors
recognized by the product route table. Native anchors still support opening
a link in another tab, downloads, external destinations and same-page
fragments. Dioxus 0.7.10 offers an optional router, but it is outside the
locked graph. The existing seven-route table and platform history APIs cover
this product without extending that graph.

A route or query change presents the new content, updates the document title
and description, focuses the main landmark, and starts at the top or at a
supported fragment. Direct document entry leaves the normal initial focus
available, including the skip link. The header, footer and theme stay mounted.

Workbench drafts, previews, analysis results and playback live with their
route instance. Leaving Workbench or switching its query discards that
instance. Returning through a link or browser history creates a fresh draft
from the URL example (or the basic default). Imported or edited workloads
remain local to the current route and can be exported before leaving. The
playback clock releases its interval and visibility listener on unmount. A
pending fullscreen request also releases its timeout when the route task ends.

## 10. Browser storage posture

Persistent browser storage is not required for the initial candidate product.

Any future localStorage, sessionStorage, IndexedDB, or equivalent persistence requires an explicit architecture revision covering:
- size and quota;
- schema/version migration;
- corruption behavior;
- privacy and lifetime;
- failure semantics;
- trust classification.

## 11. Architecture verification obligations

This architecture record establishes component/trust/dependency ownership and records the current implemented domain boundary. Ongoing verification requires:

1. confirm or explicitly revise the component set and owners;
2. confirm or explicitly revise the client-only/no-backend product boundary;
3. prove the proposed project dependency graph is acyclic;
4. reconcile every component path to exactly one logical owner;
5. verify the trust-boundary and failure-direction model;
6. verify that no current requirement requires server authority/persistence;
7. retain framework selection as F07-owned until current evidence is evaluated;
8. keep no_std/no_alloc/no-heap language explicitly evidence-bound;
9. keep later framework/build claims blocked until their own gates pass.

## 12. Non-claims

This record does not claim:
- production readiness;
- complete schedulability analysis;
- long-term stability of the pre-release public simulation API;
- hardware WCET;
- no-heap proof;
- framework admission;
- complete workspace target-build qualification;
- browser compatibility;
- security certification;
- server-side functionality.
