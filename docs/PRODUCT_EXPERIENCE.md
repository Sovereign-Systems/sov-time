# Product experience and verification

SOV-TIME presents exact scheduling decisions and finite traces for the same admitted scenario. The product site includes the workbench, an example library, algorithm explanations, documentation, architecture, and public project information. The [deployment guide](DEPLOYMENT.md) documents local serving and the container and Kubernetes delivery paths.

The sticky header holds the current page, a workbench shortcut and System, Light and Dark controls. On narrow viewports, **Menu** opens the same navigation links. Escape closes it and restores keyboard focus. The workbench puts execution settings and run controls above the task editor and offers **View results** after a run.

## Workbench

| Area | What to use |
| --- | --- |
| Task editor | Edit IDs, execution, period, deadline, and display color. Duplicate creates a unique ID. Clear asks for confirmation. |
| Settings | Choose EDF, RM, or DM and configure the horizon and three resource bounds. |
| Analysis | Read the typed verdict, requested resource limits, and any exact demand, response, or utilization witness. |
| Simulation | Inspect the termination, requested and covered ticks, committed segment count, and total idle ticks in those segments. |
| 3D playback | Open the 3D explorer from the processor timeline. Play, pause, select an interval, or enter an exact tick from the selected policy's committed trace. |
| Comparison | Run all three policies under identical task rows and resource settings. Select a policy to inspect its results and timeline. |
| Scenario files | Preview imports, export current valid input, or load reference examples. |

The timeline scales to the selected time window and renders at most 50 committed segments per page. It identifies idle time, task colors, and a deadline-miss marker when the miss is in view. The same exact ticks and durations are available in the segment table. Zoom changes the display scale. Color choices and zoom stay outside schema version 1.

The current analysis API provides an exact utilization fraction when it returns an overload witness. Other results explicitly indicate that this witness is unavailable. The application rejects out-of-model task inputs before invoking the current proofs.

## Visual identity

The original stepped logo refers to a dispatch trace. The cyan stroke and emerald endpoint sit on a grid shared with the landing illustration and project banner. Use the SVG mark at small sizes and alongside the SOV-TIME wordmark. Use the banner or the 1200 × 630 social PNG when a larger surface is available.

The stylesheet defines roles for the navy and graphite dark palette and the slate light palette. Cyan identifies links and primary actions. Emerald, amber, and red accompany visible verdict labels. Numeric inputs and time-axis details use a monospace font stack. Components share border, spacing, focus, and surface tokens. The system theme follows the browser preference, and explicit theme selection controls a single bounded local preference. Motion is reduced when requested by the system.

- [Logo](../apps/web/static/brand/mark.svg)
- [Project banner](../apps/web/static/brand/banner.svg)
- [Social preview](../apps/web/static/brand/social.png)
- [Theme and component tokens](../apps/web/static/workbench.css)

When publishing a public hostname, use its absolute social-image URL in the static document metadata. The repository includes the asset and a same-origin path.

## Screenshots

These are Chromium captures of the working browser application. The interactive processor on the homepage is labeled illustrative. The workbench uses the committed trace for the selected policy. The 3D guide covers the controls, renderer and browser measurements. [3D experience](3D_EXPERIENCE.md)

| View | Capture |
| --- | --- |
| Product home | [Interactive processor, dark theme](assets/3d-home.webp) |
| Homepage comparison | [Live RM deadline miss](assets/home-live.webp) |
| Workbench | [Desktop comparison with a live timeline](assets/workbench.webp) |
| 3D scheduling explorer | [Committed DM trace](assets/3d-workbench.webp) |
| Algorithms | [Worked EDF, RM and DM examples](assets/algorithms.webp) |
| Examples | [Reproducible scenario library](assets/examples.webp) |
| Documentation | [Browser quick start and replay guide](assets/docs.webp) |
| Architecture | [Interactive component map](assets/3d-architecture.webp) |
| About | [Engineering practice and collaboration](assets/about.webp) |
| Mobile | [Scenario controls at 360 pixels](assets/workbench-mobile.webp) |

## Accessibility checks

Chromium exercised keyboard entry through the skip link, keyboard activation of analysis, a focusable timeline segment, accessible field errors, theme switching and the system media preferences. It checked for page overflow at 360, 768, 1280 and 1920 pixels, including a 32-task case. The timeline and comparison table have their own scroll regions.

The axe-core 4.11.1 audit covered all seven destinations, the not-found view, and the populated workbench in dark and light. After the documented quick-link target-size correction, the final sweep reported zero automated violations. It left contrast checks incomplete on portions of the gridded hero and a zoom control. Token checks for those combinations measured text contrast from 7.63:1 to 15.56:1, and input border contrast from 4.03:1 to 4.49:1. These checks cover the tested states. A full WCAG 2.2 AA assessment and assistive-technology compatibility remain separate.

## Performance evidence

Observed on December 3, 2026, using the pinned release build of `a32b067` and Chromium 156 on the Linux verification host. Loading times depend on the test device and delivery environment.

| Observation | Local result |
| --- | ---: |
| WASM binary | 1,084,788 bytes |
| WASM gzip size, measured with `gzip -n` | 285,470 bytes |
| Complete static distribution | 1,222,571 bytes |
| Core stylesheet | 14,691 bytes |
| First visible home and diagram on a new Chromium profile, loopback | 413.1 ms |
| Keyboard submit to the first plotted page, 32-task reference scenario | 31.3 ms |
| Keyboard submit to an inconclusive verdict, maximum-budget reference scenario | 35.0 ms |

These are individual local measurements. The dependency lockfile introduced no new resolved package in this increment. The browser adapter directly names the already-locked `web-sys` version for location, title and theme storage. The chart bounds each rendered page independently of total trace capacity, and the current export link is recomputed on changes to scenario input.

## Defensive verification

- The browser checks file size before reading. The decoder rechecks the byte count, validates UTF-8 and version, and applies only the previewed file.
- Task fields stay textual across the browser boundary until Rust parses them into exact unsigned integers.
- Input rendering uses Dioxus text and standard form values. External project links and download MIME type are fixed.
- No scenario content is sent to the application server or stored in browser storage by default. The theme adapter accepts only system, light, and dark.
- NGINX applies same-origin resource directives and the tested image runs as non-root with a read-only root under the verification configuration.
- RustSec checked the committed lockfile and Gitleaks checked public history and the staged implementation diff. The reported scopes yielded no findings.

See the [security model](SECURITY_MODEL.md), [reporting policy](../SECURITY.md), and [GitHub Actions evidence](https://github.com/Sovereign-Systems/sov-time/actions/workflows/verify.yml).
