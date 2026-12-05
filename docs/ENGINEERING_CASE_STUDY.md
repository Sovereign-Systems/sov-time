# Building and checking an exact scheduling workbench

SOV-TIME lets engineers investigate how EDF, RM, and DM schedule independent
synchronous periodic tasks on one preemptive processor. Task times use exact
integer ticks, with `0 < C ≤ D ≤ T`. The workbench shows three different kinds
of evidence: an analysis verdict, committed trace coverage, and the witness
associated with a missed deadline or failed proof. A finite trace can end even
when an analysis is inconclusive.

## Reproduce three examples

| Workbench example | Observable result |
| --- | --- |
| **Same workload, different priorities** | EDF and DM cover 20 ticks. RM records Task 2 missing its deadline at tick 1. Select each policy to inspect its committed trace. |
| **Budget-limited evidence** | A small simulation budget stops the trace at its committed prefix. The result preserves the distinction between budget exhaustion and a missed deadline. |
| **Completion at the deadline** | The job runs on `[0, 2)` and completes exactly at deadline 2. The run reaches the requested horizon. |

Launch the examples locally with `/workbench?example=compare`,
`/workbench?example=budget`, and `/workbench?example=exact`. The browser smoke
suite checks the committed example fixtures, keyboard submission, and
versioned scenario download and reimport.

## Architecture and correctness

The dependency-free `no_std` domain owns checked integer arithmetic, ordering,
analysis and simulation. The application validates admitted contracts and
orchestrates calls. Browser interop handles files and browser effects. Dioxus
renders the results, and the single-processor SVG projection and playback both
consume the committed trace. [Architecture](ARCHITECTURE.md) · [Mathematical model](MATHEMATICAL_MODEL.md)

The reference oracle independently enumerates job releases, deadlines and
execution ticks. It compares decisions, witnesses, trace coverage and
termination through the production API in native debug, native release and
Chromium running WebAssembly. The oracle checks 33,408 base policy cases,
57 named order/policy comparisons and 456 endpoint comparisons. The native
suite discovers one oracle test function. The same source runs inside the
standalone WASM harness, outside the product workspace.

## From correction to delivery evidence

The parser now lives in the browser adapter that owns its resource and syntax
contract. Public imports and parsing behavior were preserved. A deterministic
codec campaign checked 1,000 valid round trips and 10,000 single edits. Native
checks distinguish a valid spelling change from a typed rejection, and the
browser verifies representative byte, task and numeric bounds. The build
controller validates effective inputs and every expected output file before
promoting a fresh generation. The controlled path detects undeclared Cargo
profile overrides and input drift. Development startup uses the same
generation and output checks. Chromium also exercises the static recovery
page with the generated module or WASM request blocked.

The refreshed screenshots and 10-second demonstration were captured from the
corrective mission’s Docker-served build. The video shows camera movement on the
illustrative processor and playback on the single-processor committed trace.
[Browser demonstration](assets/sov-time-3d-demo.mp4) · [Startup recovery](assets/startup-recovery.webp)

The verified local delivery build contained 1,481,543 raw WASM bytes. In one
headless Chromium 156 run with graphics acceleration disabled, the home and
processor became visible after 336.8 ms, the 32-task scenario produced its
first timeline page after 33.2 ms, and opening its 3D window took 19.8 ms. These
are individual measurements on one environment. The delivery candidate still
requires independent qualification, a supported browser and hardware
matrix, and manual evidence for the contrast checks flagged by axe-core.
[Verification evidence](FINAL_CANDIDATE.md)
