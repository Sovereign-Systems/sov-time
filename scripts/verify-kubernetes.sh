#!/usr/bin/env bash
set -euo pipefail

work="${1:?Pass a new output directory for Kubernetes verification}"
mkdir -- "$work"
policy=governance/external-tools.json
for pair in kustomize-5.7.1-linux-amd64:kustomize kubeconform-0.7.0-linux-amd64:kubeconform; do
  id="${pair%:*}"
  name="${pair#*:}"
  url="$(python3 -c 'import json,sys; print(next(t["url"] for t in json.load(open(sys.argv[1]))["tools"] if t["id"] == sys.argv[2]))' "$policy" "$id")"
  curl --fail --silent --show-error --location --retry 2 --max-time 60 "$url" -o "$work/$name.tar.gz"
  python3 scripts/verify-tool-archive.py "$policy" "$id" "$work/$name.tar.gz" "$work/$name" > "$work/$name-identity.json"
done
"$work/kustomize" version | tee "$work/kustomize-version.txt"
"$work/kubeconform" -v | tee "$work/kubeconform-version.txt"
"$work/kustomize" build deploy/kubernetes > "$work/rendered.yaml"

schema_root=https://raw.githubusercontent.com/yannh/kubernetes-json-schema/e62c03bd5a52fd34ff6ac28d083e2a300e0ae7c1/v1.33.1-standalone-strict
for file in deployment-apps-v1.json service-v1.json; do
  curl --fail --silent --show-error --location --retry 2 --max-time 60 "$schema_root/$file" -o "$work/$file"
done
printf '%s  %s\n' \
  8a4163cd36194edf94abdedff96b5bd8f612f76818a2a3767b35d1c72b8a7868 "$work/deployment-apps-v1.json" \
  8bf019854daed511e7c174896a898173fa65d88ec5937c687a37303d4cc9351b "$work/service-v1.json" \
  | sha256sum --check | tee "$work/schema-check.txt"
"$work/kubeconform" -strict -summary -kubernetes-version 1.33.1 \
  -schema-location "$work/{{.ResourceKind}}{{.KindSuffix}}.json" "$work/rendered.yaml" | tee "$work/schema-results.txt"
