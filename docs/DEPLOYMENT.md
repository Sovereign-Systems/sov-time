# Build and deploy the browser workbench

The workbench runs in the browser. The delivery image serves the verified static release files.

## Local release build

Install Rust from the pinned toolchain file and add its WebAssembly target:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked --version 0.2.130 --bin wasm-bindgen wasm-bindgen-cli
scripts/build-web.sh
python3 -m http.server --bind 127.0.0.1 --directory .local/web-dist 3000
```

Open `http://127.0.0.1:3000/`. The browser smoke test requires Node.js 24 and Chromium. Run `node scripts/smoke-web.mjs` after building the assets, or set `CHROMIUM` to the executable path.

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
accepts at most 32 unique tasks. The application validates domain constraints
such as positive execution and `C <= D <= T` when running a scenario.

## Container

```sh
docker build -t sov-time:local .
scripts/smoke-container.sh sov-time:local
docker run --rm --read-only --tmpfs /tmp --cap-drop=ALL -p 127.0.0.1:3000:8080 sov-time:local
```

The image uses a digest-pinned unprivileged NGINX runtime. Its readiness page is `/`, and `/healthz` reports server liveness.

## Release and deployment

CI verifies the workspace, builds the WASM artifact, packages it, runs Chromium against that image, validates the manifests, and tests rollout and the browser workflow on a temporary Kubernetes cluster. A `v*` Git tag publishes the exact image that passed the checks. The publishing job records the image digest in its summary.

Render the deployment and service with `kubectl kustomize deploy/kubernetes`. In the environment's deployment configuration, replace the placeholder image with the verified GHCR image digest before applying the manifest:

```yaml
images:
  - name: ghcr.io/sovereign-systems/sov-time
    newName: ghcr.io/sovereign-systems/sov-time
    digest: sha256:<verified digest>
```

A private registry package requires a pull credential provisioned in the deployment namespace. After applying, run `kubectl rollout status deployment/sov-time` and exercise the browser workflow through the service. To roll back, restore the previous known-good digest in the environment configuration and apply it again.
