# SOV-TIME delivery plan

## Original starting point

This plan starts from published main at `d884ae8a0097fcd94989690e40fa294d64fc7a9e`. Keep the existing domain, public value types, deterministic ordering, checked arithmetic, and test suites. The supported model is one preemptive processor, independent synchronous periodic tasks, abstract integer ticks, and constrained deadlines (`C <= D <= T`). EDF, RM, and DM have bounded simulation selectors. The D16 simulation engine, exact utilization, and timeline are implemented internally. D17 adds deterministic simulation properties. The full workspace does not currently load because listed web members are missing. Application, contracts, and browser interop currently have manifests and structure records without Rust entry source.

## Delivery order and acceptance

| Stage | Work | Acceptance |
| --- | --- | --- |
| Baseline and engineering preflight | Preserve the exact published starting point and check host and WASM baselines. Resolve the governing Rust and specialized profile revisions, applicability, allowed effects, and evidence for each implementation increment. | Exact revisions, affected paths, profile decisions, commands, and exit statuses are recorded. Isolated domain receipts are scoped to the domain. |
| D12 and D13 | Resolve the existing theorem-source admission holds. Implement bounded fixed-priority response-time analysis and constrained-deadline EDF demand-bound analysis inside the domain. Use checked exact arithmetic and explicit work limits. | Canonical theorem vectors cover schedulable and unschedulable results, equality, overflow, budget exhaustion, witness validity, and the model assumptions. Preserve the difference between unsupported models, inconclusive analysis, and execution errors. |
| D17 and D18 | Retain the qualified properties, complete the two pending theorem-dependent property families, and close the domain API for the identified consumers. | Analysis witnesses and selected analysis/simulation cross-checks pass. Public examples, compile-fail boundary checks, topology, and no-heap evidence cover the exact qualified target. |
| A01–A05 | Build bounded versioned contracts and application orchestration. Validate data at the contract edge, convert with domain constructors, call the domain, and map outcomes without discarding semantics. | Exact large integer round trips, schema-version rejection, task and output bounds, duplicate identities, malformed data, and application-to-domain parity are tested. |
| F06–F08 | Resolve the specialized build-world/profile holds and qualify browser dependencies, codec, WASM target, Dioxus tooling, feature sets, and component boundaries before admission. | Native and WASM dependency graphs match the component manifest. The browser effect adapter depends on contracts and the application remains framework-free. Build artifacts and dependencies have recorded versions and provenance. |
| W01–W10 | Implement the Dioxus browser workflow for editing tasks, selecting EDF/RM/DM, choosing the horizon and work bounds, importing/exporting scenarios, and running analysis and simulation. Render typed outcomes and a bounded timeline with keyboard-accessible controls and a readable event/segment view. Keep the web entry thin. | Browser tests cover a valid scenario, invalid input, exact import/export, deadline misses, incomplete runs, policy selection, timeline output, and mobile and keyboard use. Browser responsiveness is checked at the supported maximum workload. |
| V01–V06 | Close assurance, security, documentation, and delivery. Put checked commands into CI, package the WASM assets, and validate Docker and Kubernetes delivery using the same release artifact. | Evidence covers format/check/Clippy/build/test/rustdoc, WASM browser execution, dependency audits, image smoke tests, manifest validation, and deployment smoke tests. Public documentation matches observed capabilities. |

The delivered baseline implements D12/D13 analysis, D17 analysis-to-simulation checks and D18 public operation boundaries. Contracts, application, browser interop and the Dioxus client now build together using the recorded browser-only profile. The current product experience adds structured editing, a comparison matrix, interactive timelines, and a routed educational site. Source-bound evidence and publication status remain recorded per increment.

## 3D experience increment

The 3D work starts at `a818fdd843c572224353dddad2e1fadc133afe58`. Keep the scheduling engine and exact tables as the source of record. Use a bounded Rust projector for the illustrative processor and committed traces, and expose the actual dependency relationships on the architecture page. Verify camera interactions, exact playback and policy switching with graphics acceleration disabled. Check the final browser build, capture the demonstration in Chromium, compare the release bundle, and publish the verified commits to `main`.

## Verification and release

- Preserve the unit and integration suites. For behavioral changes, capture semantic RED, GREEN, and refactor evidence. Track build world, target, source revision, features, test counts, and exit status in local `SESSION-RECORDS`.
- Test maximum task cardinality, horizon and deadline endpoints, same-tick ordering, atomic failures, overflow, and bounded exhaustion. Exercise malformed and oversized imports before full payload materialization. Keep exact time values across the browser boundary.
- Review browser input, file handling, dependency supply chain, response headers, and runtime resource limits. Use Daybreak when the account is eligible. Record actual local findings and tool limitations.
- Update architecture, mathematical assumptions, API and error guides, browser workflows, threat model, reproducible build instructions, deployment, and changelog alongside the behavior each describes.
- In CI, gate changes on the native matrix, target-specific WASM checks, headless browser workflows, documentation checks, and dependency policy. Build a versioned release artifact once, verify its digest and provenance, and promote the same artifact through delivery.
- Build a multi-stage Docker image for the qualified delivery architecture. Verify it runs as non-root, serves correct WASM MIME types and security headers, and answers health probes. Provide Kubernetes deployment and service manifests with probes, resource requests and limits, and a restricted security context. Validate against a test cluster before release and document rollback to a prior digest.
- Review each verified diff, stage explicit paths, make a focused commit, and use a normal fast-forward push to `main`. Check the remote revision after publication. Keep standards, handoffs, and session records local.

## December 4 corrective engineering mission

The corrective work starts at `24f9a1100b88d1f76821d26a0125ae60c8ccc6d6`. Keep the
browser-only product and exact scheduling domain. Review the closure package
without executing its tooling on intake.

- Reconcile physical sources, invariants, ownership and public API contracts.
  Preserve parser behavior and verify it through the original public facade.
- Run the independent reference against native debug/release targets and the
  actual WASM browser harness. Count test functions separately from semantic cases.
- Bind tools and profiles, verify output before atomic publication, and exercise
  reuse, failure, and repair through the normal startup command.
- Run Chromium against the Docker delivery, retain all 24 axe receipts, and
  validate rendered Kubernetes objects against pinned schemas. Run a temporary
  cluster where supported.
- Retain exact source and artifact identities, component and license evidence,
  scan results, unresolved acceptance rows, and the independent handoff in
  local SESSION-RECORDS. Refresh the browser captures and case study.
- Publish verified commits to main. Independent qualification and production
  release remain separate decisions.
