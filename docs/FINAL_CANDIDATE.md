# Final candidate verification

Run `bash scripts/start-web.sh` from the repository root after installing the pinned Rust, WASM and Node.js tooling. It checks the local distribution and prints its loopback URL. [Deployment guide](DEPLOYMENT.md)

## Product verification

- Chromium verified all seven routes through direct entry, links, refresh, Back and Forward, and new tabs. Checks covered the sticky header during scroll, the skip link, mobile menu touch and keyboard activation, Escape focus restoration, theme persistence, fragment links after WASM initialization, and missing asset responses.
- Route checks covered 360, 768, 1280 and 1920 pixels in both themes. axe-core reported zero automated violations in the audited states. Automated contrast checks remained incomplete for parts of the hero grid and some camera glyphs.
- Browser regressions checked the real scenario download, byte-exact reimport, reselection of the same file, malformed and oversized imports, and every published scenario link. Native examples check the documented mathematical outcomes.
- The default workload still covers 20 ticks with two tasks, 11 idle ticks and 15 committed segments. Under equivalent comparison inputs, EDF and DM cover 20 ticks with six idle ticks and 15 segments. RM records the miss of Task 2 at tick 1 and commits one segment.
- Browser checks verify exact 2D and 3D selection through the end of the trace and timestamps above the JavaScript safe-integer range. Closing 3D, changing policy and handling a hidden document all released the running interval. Headless and isolated windowed Chromium exercised the in-page expanded layout after the native fullscreen request did not complete. Native fullscreen remains unverified on a physical desktop.

## Build and security evidence

Rust 1.99.1 formatting, check, build, 160 workspace tests, native and WASM Clippy, and rustdoc passed. RustSec checked the 325 resolved dependencies. Gitleaks checked repository history and staged text changes. Daybreak remained unavailable to this workspace. A second same-toolchain release build produced byte-identical static files. The domain, application, contracts and dependency lockfile match the starting revision.

The delivery workflow tests the loopback startup, runs Chromium against a restricted NGINX container, validates the Kubernetes resources and exercises a temporary deployment. On main it uploads a verified static distribution and manifests. [GitHub Actions](https://github.com/Sovereign-Systems/sov-time/actions/workflows/verify.yml)

## Performance sample

Both builds used Chromium on Linux with graphics acceleration disabled and the pinned release toolchain. The observations are individual smoke-run samples and include polling by DevTools. The compressed distribution is a normalized tar archive through `gzip -n`.

| Observation | Baseline `80eeddd` | Candidate |
| --- | ---: | ---: |
| Raw WASM bytes | 1,347,844 | 1,470,528 |
| Gzipped WASM bytes | 341,228 | 362,852 |
| Complete distribution bytes | 1,508,214 | 1,636,399 |
| Gzipped distribution bytes | 409,001 | 431,090 |
| Navigation to visible home and processor | 317.6 ms | 374.2 ms |
| Keyboard submit to initial timeline with 32 tasks | 25.2 ms | 34.7 ms |
| Open the 3D window for the 32-task workload | 12.0 ms | 10.1 ms |

The workbench reuses the bounded projection while the camera and segment window are fixed. In a separate 1.2-second DM playback probe, sampled renderer task time was 38.5 ms on the baseline and 49.3 ms on the candidate. Used V8 heap at 3D open was approximately 1.71 MB and 1.79 MB respectively. These samples do not establish a performance gain, a full accounting of WASM memory, or timing on low-spec hardware.

[Product screenshots](PRODUCT_EXPERIENCE.md#screenshots) · [Recorded browser demo](assets/sov-time-3d-demo.mp4) · [3D and playback controls](3D_EXPERIENCE.md)
