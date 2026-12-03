# Deployment candidate verification

Run `bash scripts/start-web.sh` after installing the pinned tools. The startup test runs the pinned tool checks and verifies reuse of a valid distribution, port conflicts, clean shutdown and repair of a corrupt WASM artifact. [Setup and route rules](DEPLOYMENT.md)

The reported deep-link 404 was reproduced on the same release files with a generic Python directory server. The route-aware server returned the workbench at that URL. The candidate also distinguishes unknown product paths from missing assets. In Chromium, all seven product destinations opened directly, from internal links and in new tabs. Reload, Back, Forward, query parameters, trailing slashes, dynamic titles, visible navigation state and WASM initialization were tested. The same browser matrix runs through NGINX in a restricted container and a temporary Kubernetes deployment. [CI workflow](https://github.com/Sovereign-Systems/sov-time/actions/workflows/verify.yml)

## Browser evidence

- Native checks cover locked workspace tests, rustfmt, Cargo check, native and WASM Clippy, and rustdoc. The example suite independently checks the 32-task tie, the split between exhausted analysis and completed simulation, and exact trace-capacity exhaustion. Chromium checks those browser flows alongside existing import/export, invalid input, navigation and policy cases.
- Chromium 156 exercised 360, 768, 1280 and 1920 pixels in both site themes. The axe-core audit found no automated violations in the audited states after correcting light-theme contrast in the processor showcase. Some contrast checks on the grid and camera symbols remained incomplete. The audit does not establish WCAG conformance or comprehensive assistive-technology compatibility.
- Exact trace seeking and stepping were checked above JavaScript's safe integer range. A separate browser probe confirmed the playback tick paused when the document reported hidden and the scoped interval was cleared on close. Headless Chromium exercised native fullscreen's timeout path and kept the seek control and 2D timeline usable.
- RustSec scanned the locked dependency graph. Gitleaks checked repository history and staged changes. The browser transport remains same-origin, scenario values use typed parsing, and the display adapter confines untrusted values to text and validated geometry. [Security model](SECURITY_MODEL.md)

## Bundle and responsiveness

Baseline source was `8694e32`. The browser checks used a fresh Chromium 156 profile on Linux with graphics acceleration disabled. Measurements used local loopback, pinned release tooling and the same supplied scenarios. Timings are individual observations. The compressed distribution measures a normalized tar stream of all static files through `gzip -n`.

| Observation | Baseline | Candidate |
| --- | ---: | ---: |
| Raw WASM bytes | 1,284,379 | 1,347,844 |
| WASM bytes with gzip | 328,519 | 341,228 |
| Complete distribution bytes | 1,425,056 | 1,508,214 |
| Compressed distribution bytes | 382,009 | 409,002 |
| Navigation to visible homepage and processor | 400.9 ms | 356.6 ms |
| Keyboard submit to the first plotted page, 32 tasks | 37.6 ms | 32.3 ms |
| Open the 3D window for that 32-task workload | 14.5 ms | 14.0 ms |

Equivalent DM comparison probes of the product increment at `e507ebb` measured about 1.58 MB and 1.61 MB of V8 used heap with the 2D trace, then 1.66 MB and 1.70 MB after opening 3D, for baseline and candidate respectively. These are single pre-GC snapshots from DevTools. They exclude a comprehensive accounting of WASM memory, allocator behavior and GPU memory. In the candidate, the sampled renderer task duration rose by 40.0 ms across 1.2 seconds of playback and by 2.9 ms across 1.4 seconds with an injected hidden document flag. The hidden tick stayed unchanged and the registered playback interval was removed on close. These observations do not establish a hardware or worst-case execution budget.

## Graphics and delivery

The Rust projection still draws a bounded set of shaded SVG faces. It works with Chromium graphics acceleration disabled and has no continuously running camera loop. A direct WebGL2 path would require graphics context recovery, shader ownership and separate resource accounting. WebGPU would also need a capability gate and shading pipeline. The measured SVG timing and the need for a low-specification path did not justify a dedicated renderer or additional rendering dependencies for this workload. The measurements above characterize SVG. A renderer-to-renderer benchmark was outside this evidence.

The native and WASM builds share one lockfile and exercise their target-specific dependencies. The NGINX image is pinned by digest. CI uploads the verified static distribution and rendered Kubernetes configuration. Rollback restores the previous tested image digest. [Deployment and rollback](DEPLOYMENT.md)
