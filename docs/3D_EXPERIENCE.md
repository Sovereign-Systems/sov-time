# 3D experience and recorded playback

The homepage illustrates ready jobs, a single processor and trace output. Use the arrow controls to orbit or tilt, **+** and **−** to zoom, and **Reset camera** to restore the initial view. The three labeled stages explain the data flow. **Show 2D illustration** switches to the original static diagram.

![Illustrative processor on the SOV-TIME homepage](assets/3d-home.webp)

## Explore a committed trace

1. Load **Same workload, different priorities** in the workbench and select **Compare EDF / RM / DM**.
2. Select a policy from the matrix, then choose **Open 3D playback**. The explorer identifies the selected policy and the actual covered horizon.
3. Press **Play**, choose a speed, drag the seek slider, or enter an exact decimal tick with **Go to tick**. **Restart** pauses at tick zero. Select a block or use the segment list to seek to its start. Use the camera controls and the window buttons to inspect the trace.

**Back one tick** and **Forward one tick** pause playback and move one exact tick within the committed coverage. An active task shows its configured execution, period and relative deadline. On browsers that support the Fullscreen API, use **Fullscreen** to expand the explorer, and **Exit fullscreen** or Escape to return.

The scene has one lane. Colored blocks identify tasks, low gray blocks identify idle intervals, and a red marker and text report the first recorded deadline miss. At the end of a committed trace there is no active interval. The 2D timeline and exact table remain below the explorer. The table also provides the authoritative labels when neighboring short intervals are hard to distinguish in the projection.

![3D explorer displaying a committed DM trace in the workbench](assets/3d-workbench.webp)

[Watch the 10-second Chromium demonstration](assets/sov-time-3d-demo.mp4)

## Understand the implementation

- **Rendering.** The Rust presentation layer projects shaded prisms through a bounded orthographic camera and emits SVG polygons through Dioxus. Direct WebGL2 via the already-pinned `web-sys` supports browser WASM, but would require shader and GPU context lifecycle management. WebGPU would add browser capability and rendering dependencies for a scene with at most 54 objects and 162 visible faces. With SVG the existing delivery, browser compatibility, and dependency footprint suffice. The renderer initializes with GPU acceleration disabled and has no continuous camera loop.
- **Bounds.** The optional workbench scene mounts after the user opens it. Geometry covers at most 50 committed intervals per window. Each frame is derived from that bounded slice. The timer is registered during playback, skips updates in a hidden document, and is cleared on pause, closing the view or changing policy. Camera movement is user-controlled and playback starts paused.
- **Time.** Segment selection uses half-open `[start, end)` intervals. Phase and seek arithmetic use Rust integers to preserve the full `u64` tick range. The nominal 1× speed traverses the recorded horizon in 20 wall-clock seconds using a 100 ms timer. The speed controls affect presentation pacing. The solver and simulator produce the same outcomes independently of the view. Floating-point coordinates and the minimum visible block width only affect the rendered scene.
- **Software architecture.** The interactive map follows the existing responsibilities and project dependency graph. It distinguishes browser delivery and entry-point startup from imports. Select any of its seven components to see its responsibilities and connected components. [Architecture reference](ARCHITECTURE.md)

![Architecture explorer with Domain selected and its responsibilities displayed](assets/3d-architecture.webp)

## Verification on the December 3, 2026 build

Local Chromium 156 ran against the release container with `--disable-gpu`. It exercised projection, camera reset, the static homepage fallback, policy switching, a recorded deadline miss, exact seeking above JavaScript's safe integer limit, pause, restart, speed, and window size. It also checked page overflow at 360, 768, 1280 and 1920 pixels. The axe-core audit reported zero automated violations in the tested states, including the open explorer at 360 pixels, and left some contrast checks incomplete. This is a browser smoke test, with the remaining accessibility coverage recorded in the product guide. [Product verification](PRODUCT_EXPERIENCE.md)

| Chromium and release build observation | Local result |
| --- | ---: |
| Baseline WASM at `a818fdd` | 1,084,740 bytes |
| WASM with the processor, architecture and playback features | 1,284,379 bytes (+18.4%) |
| WASM gzip size with `gzip -n` | 328,519 bytes |
| Navigation to the rendered home heading and 3D polygons in a new profile | 403.5 ms |
| Keyboard submit to initial 2D timeline with 32 tasks | 40.8 ms |
| Opening the 3D explorer for that 32-task workload | 20.5 ms |

The timings are single measurements from a local loopback run. Bundle size reflects the complete browser build. The renderer and playback add no new resolved Rust package. The browser adapter uses the already-locked MIT/Apache-2.0 `wasm-bindgen` for the interval callback.

To repeat the smoke test and capture fresh screenshots and demo frames, build the WASM assets and image using the deployment guide, then run the following command. [Deployment guide](DEPLOYMENT.md)

```sh
CHROMIUM_DISABLE_GPU=1 SOV_TIME_SCREENSHOTS=.local/3d-captures \
SOV_TIME_DEMO_FRAMES=.local/3d-demo-frames scripts/smoke-container.sh sov-time:local
```
