# Project presentation drafts

## GitHub announcement

SOV-TIME is an open-source workbench for analyzing synchronous periodic workloads on one preemptive processor. Run EDF, Rate Monotonic and Deadline Monotonic on the same scenario, inspect exact proof witnesses, and replay the finite processor trace in the browser. The live comparison demonstrates a workload where EDF and DM meet the modeled deadlines and RM misses Task 2 at tick 1.

Start with the example library or build locally with the route-aware startup command. Reference scenarios, regression tests and the software architecture are available in the repository. Model feedback, independently checked workloads and contributions are welcome. [SOV-TIME on GitHub](https://github.com/Sovereign-Systems/sov-time)

## LinkedIn technical introduction

A deadline miss is easier to investigate when you can see both the mathematical evidence and what the simulated processor did. SOV-TIME puts both in a browser workbench built in Rust, Dioxus and WebAssembly. It compares EDF, RM and DM under common resource limits, keeps ticks exact, and distinguishes a completed proof from a budget-limited result. Its optional 3D view replays the same trace as the accessible 2D timeline.

The repository includes a routed local preview, independent example vectors and CI that exercises the container and a temporary Kubernetes deployment. The current model is synchronous periodic workloads on one preemptive processor. [Project and technical documentation](https://github.com/Sovereign-Systems/sov-time)

## Short demonstration description

Orbit the illustrative processor on the homepage, then watch the workbench replay the committed Deadline Monotonic trace on one processor. The controls show the current exact tick, task and interval while the original 2D timeline stays available. [10-second browser capture](assets/sov-time-3d-demo.mp4)

## Open-source project introduction

SOV-TIME is a reproducible Rust scheduling workbench for embedded engineers, researchers and students. The domain owns checked integer arithmetic and the deterministic scheduler. A Dioxus and WebAssembly interface exposes exact analysis outcomes, versioned scenarios and bounded 2D and 3D trace exploration. Contributions can start with reviewing the model, adding an independently checked scenario or improving the browser workflow. [Contribution guide](../CONTRIBUTING.md)
