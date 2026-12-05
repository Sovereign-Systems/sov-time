# Build and deploy the browser workbench

The workbench runs in the browser. The delivery image serves the verified static release files.

## Local release build

Use Node.js 24, Python 3, Bash and Rustup. Install the project's toolchain and bindgen CLI once from the repository root:

```sh
rustup toolchain install 1.99.1 --profile minimal --target wasm32-unknown-unknown
cargo install --locked --version 0.2.130 --bin wasm-bindgen wasm-bindgen-cli
bash scripts/start-web.sh
```

Open the printed loopback URL, normally `http://127.0.0.1:3000/`. The same server handles direct URLs such as `/workbench?example=compare`, refreshes and in-site navigation. Use `bash scripts/start-web.sh 3001` if the default port is occupied, or pass `0` for an available port. Stop it with Ctrl+C. Startup verifies the pinned tools, validates the current browser distribution and builds a fresh generation when files or observed build inputs change. A running preview stays on the generation it opened.

To build without starting a preview, run `node scripts/web-dist.mjs build --development`.
If this checkout predates managed generations, stop its previews and run
`node scripts/web-dist.mjs retire-legacy --previews-stopped` once. This moves
the existing distribution to a backup directory. Start the new preview normally.

Development builds resolve the locked versions through Cargo. Controlled builds
require an environment owner's reviewed input declaration, a provisioning-receipt
digest, and externally enforced filesystem and network boundaries. Generate the
observed manifest with `node scripts/capture-build-inputs.mjs /absolute/declaration.json .local/build-inputs.json`,
then omit `--development` for `build`, `check` and `export`.

A generic directory server cannot serve these direct product routes correctly.
The route-aware preview matches the NGINX delivery contract. The Chromium and
axe-core setup is documented in the [testing guide](TESTING.md).

## Static hosting route contract

Publish the contents of `.local/web-dist` at the origin root. Configure an internal rewrite to `/index.html` for `/workbench`, `/algorithms`, `/examples`, `/docs`, `/architecture` and `/about`, including the optional trailing slash. Preserve query parameters. Serve the generated files directly and return a real 404 for missing scripts, styles, WASM and images. For other page URLs, deliver the shell with HTTP 404 so the application can display its not-found page. Keep these rules ahead of any provider's general SPA rewrite. Use `application/wasm` for the binary and carry over the security headers from the verified NGINX configuration.

After the final HTTPS hostname is verified, use absolute URLs for the social image and canonical references, and generate a sitemap listing the seven canonical routes without example queries. Point the production site's indexing configuration at that sitemap and verify the generated URLs against the live route contract.

## Browser workflow

Ordinary links among product pages keep the current document, header, footer
and theme. Direct entry and refresh still use the static delivery shell.
Opening an example link uses the URL’s preset. Leaving Workbench or replacing
its query discards the unsaved draft, import preview and results. Download the
scenario before leaving if you want to keep it.

- Load an example or edit the task table. Immediate validation highlights duplicate IDs, invalid integer input, and violations of `0 < C ≤ D ≤ T`.
- Choose EDF, RM, or DM and enter a horizon. Expand **Advanced resource bounds** to change the three work bounds.
- Run one policy or compare all three under the same inputs. Pick a policy in the comparison matrix to inspect its evidence and timeline.
- Focus a timeline segment to read its exact start, end, and duration. Use the zoom, scrolling, or the segment table to navigate. Each page contains at most 50 segments.
- Select **Open 3D playback** to replay the selected policy's committed trace. The controls and existing timeline work with graphics acceleration disabled. [3D experience](3D_EXPERIENCE.md)
- Import a scenario to preview its task rows before applying it. **Download scenario** exports current valid input. Theme selection saves one visual preference. Task colors are presentation choices outside schema version 1.

## Scenario files

The workbench imports and downloads UTF-8 `.sov-time` files. Version 1 starts
with `SOV-TIME,1`, followed by a line with policy, horizon, analysis budget,
step budget, and timeline capacity. Subsequent lines have task ID, execution,
period, and deadline. For example:

```text
SOV-TIME,1
edf,20,4096,4096,1024
1,1,4,2
2,1,5,5
```

Policy values are `edf`, `rm`, and `dm`. Time fields are decimal integer ticks.
The browser rejects files larger than 65,536 bytes before reading them and
accepts at most 32 unique tasks. If the browser rejects the file read, the workbench preserves the current draft and allows another selection. The application validates domain constraints
such as positive execution and `C <= D <= T` when running a scenario.

## Container

```sh
node scripts/web-dist.mjs build --development
node scripts/web-dist.mjs export --development
docker build -t sov-time:local .local/release-export
docker run --rm --read-only --tmpfs /tmp --cap-drop=ALL -p 127.0.0.1:3000:8080 sov-time:local
```

The image uses the publisher’s digest-pinned unprivileged NGINX 1.30.8 Alpine slim runtime. Serve the site at the origin root so static resources and direct links resolve correctly. Its readiness page is `/`, and `/healthz` reports server liveness.

## Release and deployment

CI verifies the workspace, builds the WASM artifact, packages it, runs Chromium
against the image, validates the two manifests against pinned Kubernetes schemas,
and tests rollout through a temporary Kubernetes service. A separate runner
builds the distribution from source for a byte comparison. The workflow has
read-only repository permissions. Registry publication and public deployment
require a separate authorization and workflow.

Render the deployment and service with `kubectl kustomize deploy/kubernetes`. In the environment's deployment configuration, replace the placeholder image with the verified GHCR image digest before applying the manifest:

```yaml
images:
  - name: ghcr.io/sovereign-systems/sov-time
    newName: ghcr.io/sovereign-systems/sov-time
    digest: sha256:<verified digest>
```

A private registry package requires a pull credential provisioned in the deployment namespace. After applying, run `kubectl rollout status deployment/sov-time` and exercise the browser workflow through the service. To roll back, restore the previous known-good digest in the environment configuration and apply it again.
