#!/usr/bin/env bash
set -euo pipefail

image="${1:?Pass the workbench image name}"
name="sov-time-smoke-$$"
docker run -d --name "$name" --read-only \
  --tmpfs /tmp:rw,nosuid,nodev,mode=1777 --cap-drop=ALL \
  --security-opt=no-new-privileges -p 127.0.0.1::8080 "$image" >/dev/null
trap 'docker rm -f "$name" >/dev/null' EXIT

binding="$(docker port "$name" 8080/tcp)"
for attempt in {1..20}; do
  if curl -fsS "http://$binding/healthz" >/dev/null; then
    break
  fi
  sleep 1
done
curl -fsS "http://$binding/healthz" >/dev/null
headers="$(curl -fsSI "http://$binding/wasm/sov_time_web_bg.wasm")"
grep -qi '^content-type: application/wasm' <<<"$headers"
grep -qi '^x-content-type-options: nosniff' <<<"$headers"
grep -qi '^content-security-policy:' <<<"$headers"
SOV_TIME_URL="http://$binding/" node scripts/smoke-web.mjs
