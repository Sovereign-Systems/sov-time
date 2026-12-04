import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFile, writeFile } from "node:fs/promises";
import { createInterface } from "node:readline";
import test from "node:test";

function start(port) {
  // Node's test worker metadata is harness-owned, not a material build override.
  // Keep every other variable so the controlled builder still rejects unadmitted inputs.
  const childEnvironment = { ...process.env };
  delete childEnvironment.NODE_TEST_CONTEXT;
  delete childEnvironment.NODE_TEST_WORKER_ID;
  const child = spawn("bash", ["scripts/start-web.sh", String(port)], { env: childEnvironment });
  const exit = once(child, "close");
  const lines = createInterface({ input: child.stdout });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (bytes) => { stdout += bytes; });
  child.stderr.setEncoding("utf8").on("data", (bytes) => { stderr += bytes; });
  return { child, exit, lines, log: () => stdout + stderr };
}

async function listen(process) {
  for await (const line of process.lines) {
    const match = /^SOV-TIME available at (http:\/\/127\.0\.0\.1:\d+\/)$/u.exec(line);
    if (match) return new URL(match[1]);
  }
  assert.fail(process.log());
}

async function stop(process) {
  process.child.kill("SIGTERM");
  assert.deepEqual(await process.exit, [0, null]);
}

test("startup repairs artifacts, preserves a valid build and diagnoses port conflicts", { timeout: 240_000 }, async (context) => {
  const startPreview = () => {
    const preview = start(0);
    context.after(() => { if (preview.child.exitCode === null) preview.child.kill("SIGTERM"); });
    return preview;
  };

  const first = startPreview();
  const url = await listen(first);
  const direct = await fetch(new URL("workbench?example=compare", url));
  assert.equal(direct.status, 200);
  assert.match(await direct.text(), /id="main"/);

  const occupied = start(url.port);
  assert.deepEqual(await occupied.exit, [1, null]);
  assert.match(occupied.log(), new RegExp(`Port ${url.port} is already in use`));
  assert.doesNotMatch(occupied.log(), /Building the release/);
  await stop(first);

  const wasm = ".local/web-dist/wasm/sov_time_web_bg.wasm";
  const original = await readFile(wasm);
  try {
    await writeFile(wasm, "truncated artifact");
    const repaired = startPreview();
    await listen(repaired);
    assert.match(repaired.log(), /Building the release/);
    assert.deepEqual(await readFile(wasm), original);
    await stop(repaired);
  } finally {
    await writeFile(wasm, original);
  }
});
