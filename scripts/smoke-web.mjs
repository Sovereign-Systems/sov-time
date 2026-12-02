import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const dist = resolve(process.argv[2] ?? ".local/web-dist");
const assets = new Map([
  ["/", ["index.html", "text/html"]],
  ["/bootstrap.js", ["bootstrap.js", "text/javascript"]],
  ["/workbench.css", ["workbench.css", "text/css"]],
  ["/wasm/sov_time_web.js", ["wasm/sov_time_web.js", "text/javascript"]],
  ["/wasm/sov_time_web_bg.wasm", ["wasm/sov_time_web_bg.wasm", "application/wasm"]],
]);
const server = createServer(async (request, response) => {
  const resource = request.url;
  const snippet = /^\/wasm\/snippets\/(?:[\w-]+\/)+[\w-]+\.js$/.test(resource)
    ? [resource.slice(1), "text/javascript"]
    : undefined;
  const asset = assets.get(resource) ?? snippet;
  if (!asset) {
    response.writeHead(404).end();
    return;
  }
  try {
    const body = await readFile(join(dist, asset[0]));
    response.writeHead(200, { "content-type": asset[1] }).end(body);
  } catch {
    response.writeHead(500).end();
  }
});

async function until(operation) {
  for (let attempt = 0; attempt < 150; attempt += 1) {
    const value = await operation();
    if (value) return value;
    await delay(100);
  }
  throw new Error("Timed out waiting for browser state");
}

const profile = await mkdtemp(join(tmpdir(), "sov-time-chromium-"));
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const flags = ["--headless", "--disable-dev-shm-usage", "--no-first-run",
  "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank"];
if (process.env.CHROMIUM_NO_SANDBOX === "1") flags.unshift("--no-sandbox");
const chrome = spawn(process.env.CHROMIUM ?? "chromium", flags, { stdio: "ignore" });
let socket;
try {
  const port = await until(async () => {
    try {
      return (await readFile(join(profile, "DevToolsActivePort"), "utf8")).split("\n")[0];
    } catch {
      return "";
    }
  });
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = targets.find((target) => target.type === "page");
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });

  let sequence = 0;
  const pending = new Map();
  const runtimeErrors = [];
  socket.addEventListener("message", ({ data }) => {
    const message = JSON.parse(data);
    if (message.method === "Runtime.exceptionThrown") {
      runtimeErrors.push(message.params.exceptionDetails.text);
    }
    const callbacks = pending.get(message.id);
    if (!callbacks) return;
    pending.delete(message.id);
    if (message.error) callbacks.reject(new Error(message.error.message));
    else callbacks.resolve(message.result);
  });
  const command = (method, params) => new Promise((resolve, reject) => {
    sequence += 1;
    pending.set(sequence, { resolve, reject });
    socket.send(JSON.stringify({ id: sequence, method, params }));
  });
  const inspect = async (expression) => {
    const result = await command("Runtime.evaluate", { expression, returnByValue: true });
    assert.equal(result.exceptionDetails, undefined);
    return result.result.value;
  };
  await command("Runtime.enable");
  const url = process.env.SOV_TIME_URL ?? `http://127.0.0.1:${server.address().port}/`;
  await command("Page.navigate", { url });
  await until(() => inspect("Boolean(document.querySelector('button[type=submit]'))"));
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Schedulable')"));
  assert.ok(await inspect("document.querySelectorAll('tbody tr').length > 0"));

  const downloadDirectory = join(profile, "downloads");
  await command("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: downloadDirectory });
  await inspect("document.querySelector('a[download]').click()");
  const downloaded = await until(async () => {
    try {
      return await readFile(join(downloadDirectory, "scenario.sov-time"), "utf8");
    } catch {
      return "";
    }
  });
  assert.equal(downloaded, "SOV-TIME,1\nedf,20,4096,4096,1024\n1,1,4,2\n2,1,5,5\n");

  const loadFile = async (text) => inspect(`(() => {
    const scenario = document.querySelector('#scenario-file');
    const files = new DataTransfer();
    files.items.add(new File([${JSON.stringify(text)}], 'input.sov-time'));
    scenario.files = files.files;
    scenario.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await loadFile("SOV-TIME,1\ndm,5,32,16,8\n7,2,5,4\n");
  await until(() => inspect("document.querySelector('#policy').value === 'dm' && document.querySelector('#tasks').value === '7,2,5,4\\n'"));
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Completed through tick 5.')"));
  await loadFile(" ".repeat(65_537));
  await until(() => inspect("document.body.textContent.includes('Scenario file exceeds 65,536 bytes.')"));
  assert.equal(await inspect("document.querySelector('#policy').value"), "dm");

  await inspect(`(() => {
    const rows = document.querySelector('#tasks');
    rows.value = 'not a task';
    rows.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Row 1 requires')"));

  await command("Emulation.setDeviceMetricsOverride", {
    mobile: true, width: 390, height: 844, deviceScaleFactor: 1,
  });
  assert.ok(await inspect("document.documentElement.scrollWidth <= innerWidth"));
  assert.deepEqual(runtimeErrors, []);
  process.stdout.write("Browser smoke passed: WASM launch, schedule, timeline, scenario download/import, oversized and invalid input, mobile layout.\n");
} finally {
  socket?.close();
  chrome.kill();
  await new Promise((resolve) => server.close(resolve));
  await rm(profile, { recursive: true, force: true, maxRetries: 4, retryDelay: 100 });
}
