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
  ["/brand/mark.svg", ["brand/mark.svg", "image/svg+xml"]],
  ["/brand/schedule.svg", ["brand/schedule.svg", "image/svg+xml"]],
  ["/brand/social.png", ["brand/social.png", "image/png"]],
  ["/manifest.webmanifest", ["manifest.webmanifest", "application/manifest+json"]],
  ["/bootstrap.js", ["bootstrap.js", "text/javascript"]],
  ["/workbench.css", ["workbench.css", "text/css"]],
  ["/wasm/sov_time_web.js", ["wasm/sov_time_web.js", "text/javascript"]],
  ["/wasm/sov_time_web_bg.wasm", ["wasm/sov_time_web_bg.wasm", "application/wasm"]],
]);
const server = createServer(async (request, response) => {
  const resource = new URL(request.url, "http://localhost").pathname;
  const route = /^\/(?:workbench|algorithms|examples|docs|architecture|about)\/?$/.test(resource);
  const snippet = /^\/wasm\/snippets\/(?:[\w-]+\/)+[\w-]+\.js$/.test(resource)
    ? [resource.slice(1), "text/javascript"]
    : undefined;
  const fallback = route || !resource.includes(".");
  const asset = assets.get(resource) ?? snippet ?? (fallback ? assets.get("/") : undefined);
  if (!asset) {
    response.writeHead(404).end();
    return;
  }
  try {
    const body = await readFile(join(dist, asset[0]));
    response.writeHead(assets.has(resource) || snippet || route ? 200 : 404, { "content-type": asset[1] }).end(body);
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
  "--remote-debugging-pipe", `--user-data-dir=${profile}`, "about:blank"];
if (process.env.CHROMIUM_NO_SANDBOX === "1") flags.unshift("--no-sandbox");
const chrome = spawn(process.env.CHROMIUM ?? "chromium", flags, {
  stdio: ["ignore", "ignore", "pipe", "pipe", "pipe"],
  env: { ...process.env, XDG_CACHE_HOME: join(profile, "cache") },
});
let browserLog = "";
chrome.stderr.setEncoding("utf8").on("data", (data) => {
  browserLog = (browserLog + data).slice(-8_000);
});
const requests = chrome.stdio[3];
const responses = chrome.stdio[4];
const pending = new Map();
const runtimeErrors = [];
let sequence = 0;
let responseBuffer = "";
let sessionId;
const failTransport = (error) => {
  for (const callbacks of pending.values()) callbacks.reject(error);
  pending.clear();
};
chrome.on("error", failTransport);
chrome.on("exit", (code) => failTransport(new Error(`Chromium exited with status ${code}`)));
requests.on("error", failTransport);
responses.on("error", failTransport);
responses.setEncoding("utf8").on("data", (chunk) => {
  responseBuffer += chunk;
  let boundary = responseBuffer.indexOf("\0");
  while (boundary >= 0) {
    const message = JSON.parse(responseBuffer.slice(0, boundary));
    responseBuffer = responseBuffer.slice(boundary + 1);
    boundary = responseBuffer.indexOf("\0");
    if (message.method === "Runtime.exceptionThrown") {
      runtimeErrors.push(message.params.exceptionDetails.text);
    }
    const callbacks = pending.get(message.id);
    if (!callbacks) continue;
    pending.delete(message.id);
    if (message.error) callbacks.reject(new Error(message.error.message));
    else callbacks.resolve(message.result);
  }
});
const send = (method, params, target) => new Promise((resolve, reject) => {
  const id = ++sequence;
  const timeout = setTimeout(() => {
    pending.delete(id);
    reject(new Error(`DevTools command timed out: ${method}`));
  }, 15_000);
  pending.set(id, {
    resolve: (value) => { clearTimeout(timeout); resolve(value); },
    reject: (error) => { clearTimeout(timeout); reject(error); },
  });
  requests.write(JSON.stringify({ id, method, params, sessionId: target }) + "\0");
});
try {
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  ({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
  const command = (method, params) => send(method, params, sessionId);
  const inspect = async (expression) => {
    const result = await command("Runtime.evaluate", { expression, returnByValue: true });
    assert.equal(result.exceptionDetails, undefined);
    return result.result.value;
  };
  await command("Page.bringToFront");
  await command("Runtime.enable");
  const url = process.env.SOV_TIME_URL ?? `http://127.0.0.1:${server.address().port}/`;
  const open = async (path, heading) => {
    await command("Page.navigate", { url: new URL(path, url).href });
    await until(() => inspect(`document.querySelector("h1")?.textContent.includes(${JSON.stringify(heading)})`));
  };
  const chooseTheme = async (theme) => inspect(`(() => {
    const selector = document.querySelector("#theme");
    selector.value = ${JSON.stringify(theme)};
    selector.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);

  await open("/", "Deterministic real-time scheduling");
  assert.ok(await inspect("document.querySelector('.hero-preview img').complete"));
  await chooseTheme("dark");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'dark'"));
  await open("/examples", "Learn from a workload");
  assert.ok(await inspect("document.querySelector('.site')?.dataset.theme === 'dark'"));
  await chooseTheme("light");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'light'"));
  await inspect("document.querySelector('a[href=\"/workbench?example=compare\"]').click()");
  await until(() => inspect("location.pathname === '/workbench' && document.querySelector('#policy')?.value === 'rm'"));
  await command("Page.reload");
  await until(() => inspect("document.querySelector('#policy')?.value === 'rm'"));
  const history = await command("Page.getNavigationHistory");
  await command("Page.navigateToHistoryEntry", { entryId: history.entries[history.currentIndex - 1].id });
  await until(() => inspect("location.pathname === '/examples' && document.querySelector('h1')?.textContent.includes('Learn from')"));
  for (const [path, heading] of [
    ["/algorithms", "Three policies"], ["/docs", "Run it"], ["/architecture", "Small boundaries"],
    ["/about", "An open engineering"], ["/missing-route", "Page not found"],
  ]) await open(path, heading);
  await chooseTheme("system");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'system'"));
  await open("/workbench", "Scheduling workbench");
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Schedulable')"));
  assert.ok(await inspect("document.querySelectorAll('tbody tr').length > 0"));

  const downloadDirectory = join(profile, "downloads");
  await send("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: downloadDirectory });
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

  const submitByKeyboard = async () => {
    await inspect("document.querySelector('button[type=submit]').focus()");
    await command("Input.dispatchKeyEvent", {
      type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r",
    });
    await command("Input.dispatchKeyEvent", {
      type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13,
    });
  };
  await loadFile("SOV-TIME,1\nrm,20,64,32,8\n1,2,3,3\n2,2,5,5\n");
  await until(() => inspect("document.querySelector('#policy').value === 'rm'"));
  await submitByKeyboard();
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Task 2 missed its deadline at tick 5.')"));
  assert.ok(await inspect("document.querySelector('[role=status]').textContent.includes('Unschedulable')"));

  await loadFile("SOV-TIME,1\nrm,20,1,1,8\n1,2,3,3\n2,2,5,5\n");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Run the scenario')"));
  await submitByKeyboard();
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Step budget exhausted')"));
  assert.ok(await inspect("document.querySelector('[role=status]').textContent.includes('Inconclusive')"));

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
  process.stdout.write("Browser smoke passed: WASM launch, schedule, timeline, scenario download/import, bounded failures, invalid input, keyboard and mobile.\n");
} catch (error) {
  if (browserLog) process.stderr.write(browserLog + "\n");
  throw error;
} finally {
  requests.destroy();
  responses.destroy();
  chrome.kill();
  await new Promise((resolve) => server.close(resolve));
  await rm(profile, { recursive: true, force: true, maxRetries: 4, retryDelay: 100 });
}
