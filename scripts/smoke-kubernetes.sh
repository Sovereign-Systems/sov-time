#!/usr/bin/env bash
set -euo pipefail

image="${1:?Pass the locally verified image tag}"
cluster="sov-time-smoke-$$"
work="$(mktemp -d)"
export KUBECONFIG="$work/kubeconfig"
forward=
cleanup() {
  if [[ -n "$forward" ]]; then
    kill "$forward" 2>/dev/null || true
    wait "$forward" 2>/dev/null || true
  fi
  kind delete cluster --name "$cluster" >/dev/null 2>&1 || true
  rm -rf -- "$work"
}
trap cleanup EXIT

kind create cluster --name "$cluster" --wait 120s
kind load docker-image "$image" --name "$cluster"
kubectl set image -f deploy/kubernetes/deployment.yaml --local -o yaml "web=$image" > "$work/local-image.yaml"
kubectl apply -f "$work/local-image.yaml" -f deploy/kubernetes/service.yaml
kubectl rollout status deployment/sov-time --timeout=120s

kubectl port-forward --address 127.0.0.1 service/sov-time :80 > "$work/forward.log" 2>&1 &
forward=$!
port=
for attempt in {1..30}; do
  port="$(sed -nE 's/^Forwarding from 127\.0\.0\.1:([0-9]+) -> [0-9]+$/\1/p' "$work/forward.log")"
  if [[ -n "$port" ]]; then
    break
  fi
  kill -0 "$forward"
  sleep 1
done
if [[ -z "$port" ]]; then
  cat "$work/forward.log" >&2
  exit 1
fi
curl -fsS "http://127.0.0.1:$port/healthz" >/dev/null
SOV_TIME_URL="http://127.0.0.1:$port/" node scripts/smoke-web.mjs
