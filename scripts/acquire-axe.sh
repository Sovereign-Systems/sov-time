#!/usr/bin/env bash
set -euo pipefail

destination="${1:?Pass the output directory for axe-core}"
mkdir -p "$destination"
archive="$destination/axe-core-4.11.1.tgz"
digest=7dbfabdfc6062936d79c873ddbb5f811a1219fca3928bd8cc9dd81f1e65f4720
curl --fail --silent --show-error --location --retry 2 --max-time 60 \
  https://registry.npmjs.org/axe-core/-/axe-core-4.11.1.tgz -o "$archive"
node --input-type=module - "$archive" <<'JS'
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
const publisherIntegrity = "BASOg+YwO2C+346x3LZOeoovTIoTrRqEsqMa6fmfAV0P+U9mFr9NsyOEpiYvFjbc64NMrSswhV50WdXzdb/Z5A==";
const actual = createHash("sha512").update(readFileSync(process.argv[2])).digest("base64");
if (actual !== publisherIntegrity) throw new Error("axe-core archive integrity mismatch");
JS
tar -xOzf "$archive" package/axe.min.js > "$destination/axe.min.js"
printf '%s  %s\n' "$digest" "$destination/axe.min.js" | sha256sum --check
