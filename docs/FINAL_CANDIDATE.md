# Corrected delivery candidate

This report describes local technical verification of the corrective changes
developed from baseline `24f9a1100b88d1f76821d26a0125ae60c8ccc6d6`.
The branch remains a development candidate. The exact hosted runner results
are available under the workflow's individual runs. [GitHub Actions](https://github.com/Sovereign-Systems/sov-time/actions/workflows/verify.yml)

## Verification observed

| Scope | Observed result |
| --- | --- |
| Native workspace | 170 tests in debug and 170 tests in release, including integration tests and doctests. Rustfmt, native Clippy, WASM Clippy and rustdoc completed. |
| Independent scheduling oracle | Debug, optimized native and actual browser/WASM runs covered 33,408 base policy cases, 57 order/policy checks, 456 endpoints and the resource, arithmetic, committed-prefix and admission boundary suites. |
| Source records | 64 physical Rust sources map to unique source identities. The record covers 55 invariants and 32 retired paths. |
| Startup and build | The development startup test passed reuse, occupied-port reporting and repair after binary truncation. Sixteen controller tests exercised invalidation, failed promotion and physical export. |
| Docker and Chromium | The container's 15 web files matched the verified export. Chromium passed routing, themes, responsive layout, exact scenario data, timelines, playback and the three blocked startup fetches. |
| Accessibility | All 24 required states were audited. axe-core 4.11.1 reported zero automated violations and six incomplete contrast checks. |
| Kubernetes | Kustomize and kubeconform verified the Deployment and Service against digest-bound Kubernetes 1.33.1 schemas. A hosted temporary kind cluster passed rollout and the browser gate. Cloud-local kind required systemd delegation. |
| Security | RustSec checked 325 locked dependencies. Gitleaks scanned history and staged changes. The codec campaign verified 1,000 round trips and 10,000 single edits in native debug and release. Chromium also exercised the import size, encoding and option boundaries. An induced read rejection preserved the draft and allowed a successful retry. Invalid and denied theme storage both fell back to the system theme. |
| Rebuild | The verification workflow builds independently on two runners and compares all 15 distribution file identities. See the run for the exact revision. |

The pinned unprivileged NGINX 1.30.8 Alpine slim image passed the same Docker
browser checks. Using the same Trivy database, the package advisory count fell
from 346 to 18. The new image had no Critical findings and retained seven High
package findings across three advisory IDs for BusyBox and OpenSSL. These
findings remain part of the production release review.

The local browser run used Chromium 156 on Linux with hardware acceleration
disabled. The raw WASM was 1,481,543 bytes, or 362,510 bytes through `gzip -n`.
The browser distribution contained 1,650,781 bytes across 15 files. The WASM
SHA-256 was `c5d5f067f491ea66157596dcc46ba5741143409c0bc93770b6c585e5a5a57340`.

## Remaining qualification evidence

The owner’s Fedora bridge reached an older checked-out revision. The repaired
startup command was verified in cloud Linux. Qualification still needs the
corrected revision on Fedora, the adopted browser/device matrix, the manual
contrast evidence, an approved performance and memory envelope, and the
independently provisioned controlled-build and canonical observer records.

See the [engineering case study](ENGINEERING_CASE_STUDY.md), [deployment
guide](DEPLOYMENT.md), and [test procedure](TESTING.md).
