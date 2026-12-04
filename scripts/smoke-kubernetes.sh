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

node_image="kindest/node:v1.33.1@sha256:050072256b9a903bd914c0b2866828150cb229cea0efe5892e2b644d5dd3b34f"
kind create cluster --name "$cluster" --image "$node_image" --wait 120s
kind load docker-image "$image" --name "$cluster"
kubectl set image -f deploy/kubernetes/deployment.yaml --local -o yaml "web=$image" > "$work/local-image.yaml"
if [[ -n "${SOV_TIME_KUBE_EVIDENCE:-}" ]]; then
  mkdir -p "$SOV_TIME_KUBE_EVIDENCE"
  kind version > "$SOV_TIME_KUBE_EVIDENCE/kind-version.txt"
  printf '%s\n' "$node_image" > "$SOV_TIME_KUBE_EVIDENCE/kind-node-image.txt"
  kubectl version -o json > "$SOV_TIME_KUBE_EVIDENCE/kubernetes-version.json"
  cp "$work/local-image.yaml" "$SOV_TIME_KUBE_EVIDENCE/local-image.yaml"
fi
kubectl apply -f "$work/local-image.yaml" -f deploy/kubernetes/service.yaml
kubectl rollout status deployment/sov-time --timeout=120s
if [[ -n "${SOV_TIME_KUBE_EVIDENCE:-}" ]]; then
  kubectl get pods -l app=sov-time -o json > "$SOV_TIME_KUBE_EVIDENCE/observed-pods.json"
fi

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
