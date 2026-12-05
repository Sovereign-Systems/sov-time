import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createStaticServer } from "./serve-web.mjs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

// BEGIN accessibility finalization contract: tests execute these exact functions.
const EXPECTED_ACCESSIBILITY_PAGES = Object.freeze([
  "/, dark, 1920px", "/, light, 1920px",
  "/workbench, dark, 1920px", "/workbench, light, 1920px",
  "/algorithms, dark, 1920px", "/algorithms, light, 1920px",
  "/examples, dark, 1920px", "/examples, light, 1920px",
  "/docs, dark, 1920px", "/docs, light, 1920px",
  "/architecture, dark, 1920px", "/architecture, light, 1920px",
  "/about, dark, 1920px", "/about, light, 1920px",
  "home, dark", "/examples", "/algorithms", "/docs", "/architecture",
  "/about", "/missing-route", "3D playback, dark mobile",
  "comparison workbench, dark", "comparison workbench, light mobile",
]);

function summarizeAccessibility(receipts, toolSha256, toolVersion) {
  const pages = receipts.map(receipt => receipt.page);
  const counts = new Map();
  for (const page of pages) counts.set(page, (counts.get(page) ?? 0) + 1);
  const missingPages = EXPECTED_ACCESSIBILITY_PAGES.filter(page => !counts.has(page));
  const duplicatePages = [...counts].filter(([, count]) => count > 1)
    .map(([page, count]) => ({ page, count }));
  const unexpectedPages = [...counts].filter(([page]) => !EXPECTED_ACCESSIBILITY_PAGES.includes(page))
    .map(([page, count]) => ({ page, count }));
  return {
    status: "failed", toolSha256, toolVersion,
    expectedCount: EXPECTED_ACCESSIBILITY_PAGES.length,
    expectedPages: [...EXPECTED_ACCESSIBILITY_PAGES],
    count: pages.length, pages, missingPages, duplicatePages, unexpectedPages,
    coverageComplete: pages.length === EXPECTED_ACCESSIBILITY_PAGES.length
      && missingPages.length === 0 && duplicatePages.length === 0 && unexpectedPages.length === 0,
    incompleteCount: receipts.reduce((sum, receipt) => sum + receipt.incomplete.length, 0),
  };
}

async function finalizeAccessibility({ receipts, toolSha256, toolVersion,
  failure = null, writeSummary, cleanup = async () => {}, reportSecondary = () => {} }) {
  const summary = summarizeAccessibility(receipts, toolSha256, toolVersion);
  if (failure === null && !summary.coverageComplete) {
    failure = { error: new Error("Accessibility coverage differs from the exact 24-label contract") };
  }
  // Preserve the first failure, including its identity, if cleanup or persistence fails.
  const attempt = async (operation, phase) => {
    try {
      await operation();
    } catch (error) {
      if (failure === null) failure = { error };
      else {
        try { reportSecondary(phase, error); } catch { /* Retain the primary failure. */ }
      }
    }
  };
  await attempt(cleanup, "cleanup");
  summary.status = failure === null ? "executed" : "failed";
  await attempt(() => writeSummary(summary), "summary");
  if (failure !== null) throw failure.error;
  return summary;
}
// END accessibility finalization contract.

const axePath = process.env.SOV_TIME_AXE;
const axeSha256 = process.env.SOV_TIME_AXE_SHA256;
const axeVersion = process.env.SOV_TIME_AXE_VERSION;
const accessibilityDirectory = process.env.SOV_TIME_A11Y_RESULTS;
assert.ok(axePath && accessibilityDirectory && axeVersion,
  "Set SOV_TIME_AXE, SOV_TIME_AXE_VERSION, and SOV_TIME_A11Y_RESULTS for browser qualification");
assert.match(axeSha256 ?? "", /^[a-f0-9]{64}$/,
  "Set SOV_TIME_AXE_SHA256 from the separately verified tool acquisition record");
const axeBytes = await readFile(axePath);
assert.equal(createHash("sha256").update(axeBytes).digest("hex"), axeSha256,
  "Accessibility tool content identity mismatch");
const axeCode = new TextDecoder("utf-8", { fatal: true }).decode(axeBytes);
await mkdir(dirname(accessibilityDirectory), { recursive: true });
await mkdir(accessibilityDirectory);
const accessibilityReceipts = [];

const dist = resolve(process.argv[2] ?? ".local/web-dist");
const server = createStaticServer(dist);

function navigationTransition(error) {
  return ["Inspected target navigated or closed", "Execution context was destroyed.",
    "Cannot find context with specified id"].includes(error.message);
}

async function until(operation) {
  for (let attempt = 0; attempt < 150; attempt += 1) {
    try {
      const value = await operation();
      if (value) return value;
    } catch (error) {
      if (!navigationTransition(error)) throw error;
    }
    await delay(100);
  }
  throw new Error("Timed out waiting for browser state");
}

const profile = await mkdtemp(join(tmpdir(), "sov-time-chromium-"));
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const flags = ["--disable-dev-shm-usage", "--no-first-run",
  "--remote-debugging-pipe", `--user-data-dir=${profile}`, "about:blank"];
if (process.env.CHROMIUM_HEADED !== "1") flags.unshift("--headless");
if (process.env.CHROMIUM_NO_SANDBOX === "1") flags.unshift("--no-sandbox");
if (process.env.CHROMIUM_DISABLE_GPU === "1") flags.unshift("--disable-gpu");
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
let interception;
const mountFailure = "sov-time startup fixture could not mount";
let mountFailuresObserved = 0;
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
      const details = message.params.exceptionDetails;
      if (details.exception?.description?.includes(mountFailure)) mountFailuresObserved++;
      else runtimeErrors.push(details.text);
    }
    if (message.method === "Fetch.requestPaused" && interception) {
      interception(message.params.requestId);
    }
    const callbacks = pending.get(message.id);
    if (!callbacks) continue;
    pending.delete(message.id);
    if (message.error) callbacks.reject(new Error(message.error.message));
    else callbacks.resolve(message.result);
  }
});
const send = (method, params, target, timeoutMs = 15_000) => new Promise((resolve, reject) => {
  const id = ++sequence;
  const timeout = setTimeout(() => {
    pending.delete(id);
    reject(new Error(`DevTools command timed out: ${method}`));
  }, timeoutMs);
  pending.set(id, {
    resolve: (value) => { clearTimeout(timeout); resolve(value); },
    reject: (error) => { clearTimeout(timeout); reject(error); },
  });
  requests.write(JSON.stringify({ id, method, params, sessionId: target }) + "\0");
});
let browserFailure = null;
try {
  const targetId = await until(async () => {
    const { targetInfos } = await send("Target.getTargets", undefined, undefined, 30_000);
    return targetInfos.find(target => target.type === "page" && target.url === "about:blank")?.targetId;
  });
  ({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
  const command = (method, params) => send(method, params, sessionId);
  const inspect = async (expression) => {
    const result = await command("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    assert.equal(result.exceptionDetails, undefined);
    return result.result.value;
  };
  const clickPageLink = async (selector) => {
    try {
      const result = await command("Runtime.evaluate", {
        expression: `document.querySelector(${JSON.stringify(selector)}).click()`,
      });
      assert.equal(result.exceptionDetails, undefined);
    } catch (error) {
      if (!navigationTransition(error)) throw error;
    }
  };
  await command("Page.bringToFront");
  await command("Page.enable");
  await command("Runtime.enable");
  if (process.env.SOV_TIME_CORE_ORACLE_URL) {
    await command("Page.navigate", {url: process.env.SOV_TIME_CORE_ORACLE_URL});
    const oracle = await until(() => inspect(`["passed", "failed"].includes(document.body?.dataset.state)
      && {state: document.body.dataset.state, receipt: window.__SOV_TIME_CORE_ORACLE_RECEIPT__,
        diagnostic: document.querySelector("#receipt").textContent}`));
    assert.equal(oracle.state, "passed", oracle.diagnostic);
    assert.deepEqual(oracle.receipt, {
      schema: "sov-time-core-oracle/1", base_policy_cases: 33408,
      two_task_cases: 9408, three_task_cases: 24000, named_traces: true,
      resource_boundaries: true, admission_boundaries: true,
    });
    console.log(`Browser WASM oracle: ${JSON.stringify(oracle.receipt)}`);
  }
  const url = process.env.SOV_TIME_URL ?? `http://127.0.0.1:${server.address().port}/`;
  const open = async (path, heading) => {
    const destination = new URL(path, url).href;
    const previous = await inspect("performance.timeOrigin");
    await command("Page.navigate", { url: destination });
    await until(() => inspect(`performance.timeOrigin !== ${previous}
      && location.href === ${JSON.stringify(destination)}
      && !document.querySelector('#startup-shell')
      && document.querySelector("#main h1")?.textContent.includes(${JSON.stringify(heading)})`));
  };
  const routes = [
    ["/", "Product", "Deterministic real-time scheduling"],
    ["/workbench", "Workbench", "Scheduling workbench"],
    ["/algorithms", "Algorithms", "Three policies"],
    ["/examples", "Examples", "Learn from a workload"],
    ["/docs", "Documentation", "Run it"],
    ["/architecture", "Architecture", "Small boundaries"],
    ["/about", "About", "An open engineering"],
  ];
  const homeLink = (path) => `#primary-navigation a[href=${JSON.stringify(path)}]`;
  const documentMatches = (path, label, heading) => `
    location.pathname.replace(/\\/$/, '') === ${JSON.stringify(path === "/" ? "" : path)} &&
    document.title === ${JSON.stringify(`${label} | SOV-TIME`)} &&
    document.querySelector('h1')?.textContent.includes(${JSON.stringify(heading)}) &&
    Array.from(document.querySelectorAll('nav [aria-current="page"]'), link => link.getAttribute('href')).join() === ${JSON.stringify(path)} &&
    performance.getEntriesByType('resource').some(entry => entry.name.endsWith('/wasm/sov_time_web_bg.wasm'))
  `;
  const observeShell = () => inspect(`(() => {
    window.routeShell?.observer.disconnect();
    const shell = window.routeShell = {
      document, root: document.querySelector("#main .site"), header: document.querySelector(".site-header"),
      footer: document.querySelector(".site-footer"), timeOrigin: performance.timeOrigin,
      bootResources: performance.getEntriesByType("resource").filter(entry =>
        entry.name.endsWith("/bootstrap.js") || entry.name.endsWith("_bg.wasm")).length,
      startupAppearances: 0,
    };
    shell.observer = new MutationObserver(records => {
      if (records.some(record => Array.from(record.addedNodes).some(node =>
        node.nodeType === Node.ELEMENT_NODE && (node.id === "startup-shell" || node.querySelector("#startup-shell")))))
        shell.startupAppearances++;
    });
    shell.observer.observe(document.body, {childList: true, subtree: true});
  })()`);
  const assertShell = async () => {
    assert.ok(await inspect(`(() => {
      const shell = window.routeShell;
      return Boolean(shell && shell.document === document && shell.timeOrigin === performance.timeOrigin
        && shell.root === document.querySelector("#main .site") && shell.header === document.querySelector(".site-header")
        && shell.footer === document.querySelector(".site-footer") && shell.startupAppearances === 0
        && !document.querySelector("#startup-shell") && shell.bootResources ===
        performance.getEntriesByType("resource").filter(entry =>
          entry.name.endsWith("/bootstrap.js") || entry.name.endsWith("_bg.wasm")).length);
    })()`), "Expected the original document and mounted application shell");
  };
  const auditAccessibility = async (page) => {
    const injected = await command("Runtime.evaluate", { expression: axeCode });
    assert.equal(injected.exceptionDetails, undefined);
    const report = await inspect(`(async () => {
      if (!globalThis.axe?.run) throw new Error("Accessibility tool did not initialize");
      const report = await axe.run(document, { runOnly: { type: "tag",
        values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } });
      return { toolVersion: axe.version, url: location.href,
        passed: report.passes.length, incomplete: report.incomplete,
        violations: report.violations, inapplicable: report.inapplicable.length };
    })()`);
    const receipt = { page, toolSha256: axeSha256, ...report };
    accessibilityReceipts.push(receipt);
    await writeFile(join(accessibilityDirectory,
      `axe-${String(accessibilityReceipts.length).padStart(3, "0")}.json`),
      JSON.stringify(receipt, null, 2) + "\n");
    assert.equal(report.toolVersion, axeVersion);
    assert.ok(report.passed > 0, "Accessibility execution produced no passing checks");
    console.log(`Accessibility audit ${page}: ${JSON.stringify({
      toolVersion: report.toolVersion, passed: report.passed,
      incomplete: report.incomplete.length, violations: report.violations.length })}`);
    assert.deepEqual(report.violations, []);
  };
  const screenshot = async (name, selector) => {
    const folder = process.env.SOV_TIME_SCREENSHOTS;
    if (!folder) return;
    await mkdir(folder, { recursive: true });
    await inspect("document.activeElement?.blur()");
    if (selector) await inspect(`document.querySelector(${JSON.stringify(selector)}).scrollIntoView({block:"start"})`);
    else await inspect("window.scrollTo(0, 0)");
    const { data } = await command("Page.captureScreenshot", { format: "webp", quality: 86 });
    await writeFile(join(folder, name), Buffer.from(data, "base64"));
  };
  const demo = process.env.SOV_TIME_DEMO_FRAMES;
  let frame = 0;
  const demoFrame = async () => {
    if (!demo) return;
    await mkdir(demo, { recursive: true });
    const { data } = await command("Page.captureScreenshot", { format: "webp", quality: 82 });
    frame += 1;
    await writeFile(join(demo, `frame-${String(frame).padStart(3, "0")}.webp`), Buffer.from(data, "base64"));
  };
  const viewport = (width, height = 950) => command("Emulation.setDeviceMetricsOverride", {
    mobile: width < 600, width, height, deviceScaleFactor: 1,
  });
  const assertNoOverflow = async (width) => {
    await viewport(width);
    assert.ok(await inspect("document.documentElement.scrollWidth <= innerWidth + 1"), `No page overflow at ${width}px`);
  };
  const chooseTheme = async (theme) => inspect(`document.querySelector('[data-theme-choice=' + ${JSON.stringify(theme)} + ']').click()`);
  const key = async (key, windowsVirtualKeyCode, text) => {
    await command("Input.dispatchKeyEvent", { type: "keyDown", key, windowsVirtualKeyCode, text });
    await command("Input.dispatchKeyEvent", { type: "keyUp", key, windowsVirtualKeyCode });
  };

  await open("/", "Deterministic real-time scheduling");
  await until(() => inspect("document.querySelectorAll('.processor-showcase polygon').length > 20"));
  const initial = await inspect(`({
    visible: performance.now(),
    wasm: performance.getEntriesByType("resource").find(entry => entry.name.endsWith(".wasm"))?.decodedBodySize
  })`);
  console.log(`Initial browser load: ${initial.visible.toFixed(1)} ms to visible home and diagram, WASM ${initial.wasm} bytes`);
  await command("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
  await command("Input.dispatchKeyEvent", { type: "keyUp", key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
  assert.ok(await inspect("document.activeElement.classList.contains('skip')"));
  const facePoints = await inspect("document.querySelector('.processor-showcase polygon').getAttribute('points')");
  await inspect("document.querySelector('[aria-label=\"Orbit left\"]').click()");
  await until(() => inspect(`document.querySelector('.processor-showcase polygon').getAttribute('points') !== ${JSON.stringify(facePoints)}`));
  await inspect("Array.from(document.querySelectorAll('.scene-toolbar button')).find(button => button.textContent === 'Reset camera').click()");
  await until(() => inspect(`document.querySelector('.processor-showcase polygon').getAttribute('points') === ${JSON.stringify(facePoints)}`));
  await inspect("document.querySelector('.processor-showcase .preview-head button').click()");
  await until(() => inspect("document.querySelector('.hero-preview img')?.naturalWidth > 0"));
  await inspect("document.querySelector('.processor-showcase .preview-head button').click()");
  await until(() => inspect("document.querySelectorAll('.processor-showcase polygon').length > 20"));

  await viewport(360);
  await inspect("document.querySelector('.skip').focus()");
  await key("Enter", 13, "\r");
  await until(() => inspect("document.activeElement?.id === 'content' && location.hash === '#content'"));
  assert.ok(await inspect("document.querySelector('main').getBoundingClientRect().top >= document.querySelector('.site-header').offsetHeight - 1"));
  await inspect("document.querySelector('#mobile-menu').focus({preventScroll:true}); window.scrollTo(0, 430)");
  await until(() => inspect("window.scrollY > 0 && Math.abs(document.querySelector('.site-header').getBoundingClientRect().top) < 1"));
  assert.ok(await inspect("document.querySelector('#mobile-menu').matches(':focus-visible')"));
  await key("Enter", 13, "\r");
  await until(() => inspect("document.querySelector('#mobile-menu').getAttribute('aria-expanded') === 'true' && document.querySelector('#primary-navigation').getBoundingClientRect().height > 0"));
  await key("Tab", 9);
  assert.ok(await inspect("document.activeElement?.closest('#primary-navigation') !== null"));
  await key("Escape", 27);
  await until(() => inspect("document.activeElement?.id === 'mobile-menu' && document.querySelector('#mobile-menu').getAttribute('aria-expanded') === 'false'"));
  const mobileMenu = await inspect("(() => { const r = document.querySelector('#mobile-menu').getBoundingClientRect(); return { x:r.x+r.width/2, y:r.y+r.height/2 }; })()");
  const mainTop = await inspect("document.querySelector('main').getBoundingClientRect().top");
  await command("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
  await command("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [mobileMenu] });
  await command("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await until(() => inspect("document.querySelector('#mobile-menu').getAttribute('aria-expanded') === 'true'"));
  assert.equal(await inspect("document.querySelector('main').getBoundingClientRect().top"), mainTop);
  await command("Emulation.setTouchEmulationEnabled", { enabled: false });
  await key("Escape", 27);
  await until(() => inspect("document.querySelector('#mobile-menu').getAttribute('aria-expanded') === 'false'"));
  await inspect("document.querySelector('[data-theme-choice=light]').focus()");
  await key("Enter", 13, "\r");
  await until(() => inspect("document.querySelector('.site').dataset.theme === 'light' && document.querySelector('[data-theme-choice=light]').getAttribute('aria-pressed') === 'true'"));
  await chooseTheme("system");
  await until(() => inspect("document.querySelector('[data-theme-choice=system]').getAttribute('aria-pressed') === 'true'"));
  await viewport(1280);
  const navPoint = await inspect("(() => { const r = document.querySelector('#primary-navigation a[href=\"/docs\"]').getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()");
  await command("Input.dispatchMouseEvent", { type: "mouseMoved", ...navPoint });
  assert.ok(await inspect("document.querySelector('#primary-navigation a[href=\"/docs\"]').matches(':hover')"));
  await open("/", routes[0][2]);

  const verifyResponse = async (path, status, mime, shell = false) => {
    const response = await fetch(new URL(path, url), { redirect: "manual" });
    assert.equal(response.status, status, path);
    if (mime) assert.match(response.headers.get("content-type") ?? "", mime, path);
    assert.equal((await response.text()).includes('id="main"'), shell, path);
  };
  for (const [index, [path, label, heading]] of routes.entries()) {
    const destination = `${path === "/" ? path : `${path}/`}?${path === "/workbench" ? "example=compare" : "route=browser"}`;
    const current = documentMatches(path, label, heading);
    await verifyResponse(path, 200, /^text\/html\b/, true);
    await verifyResponse(destination, 200, /^text\/html\b/, true);
    await open(destination, heading);
    await until(() => inspect(current));
    assert.equal(await inspect("location.search"), new URL(destination, url).search);
    if (path === "/workbench") assert.equal(await inspect("document.querySelector('#policy').value"), "rm");
    const beforeReload = await inspect("performance.timeOrigin");
    await command("Page.reload");
    await until(() => inspect(`performance.timeOrigin !== ${beforeReload} && (${current})`));

    const [otherPath, otherLabel, otherHeading] = routes[(index + 1) % routes.length];
    const other = documentMatches(otherPath, otherLabel, otherHeading);
    await open(otherPath, otherHeading);
    await observeShell();
    const start = await command("Page.getNavigationHistory");
    const back = start.entries[start.currentIndex].id;
    await clickPageLink(homeLink(path));
    await until(() => inspect(current));
    const after = await command("Page.getNavigationHistory");
    const forward = after.entries[after.currentIndex].id;
    await command("Page.navigateToHistoryEntry", { entryId: back });
    await until(() => inspect(other));
    await command("Page.navigateToHistoryEntry", { entryId: forward });
    await until(() => inspect(current));
    await assertShell();

    await open("/", routes[0][2]);
    await observeShell();
    const point = await inspect(`(() => {
      const link = document.querySelector(${JSON.stringify(homeLink(path))});
      link.scrollIntoView({block: 'center'});
      const rect = link.getBoundingClientRect();
      return {x: rect.x + rect.width / 2, y: rect.y + rect.height / 2};
    })()`);
    await command("Input.dispatchMouseEvent", { type: "mousePressed", button: "middle", buttons: 4, clickCount: 1, ...point });
    await command("Input.dispatchMouseEvent", { type: "mouseReleased", button: "middle", clickCount: 1, ...point });
    const nextTab = await until(async () => {
      const { targetInfos } = await send("Target.getTargets");
      return targetInfos.find(target => target.targetId !== targetId && target.type === "page" && target.url === new URL(path, url).href);
    });
    const tab = await send("Target.attachToTarget", { targetId: nextTab.targetId, flatten: true });
    await until(async () => (await send("Runtime.evaluate", { expression: current, returnByValue: true }, tab.sessionId)).result.value);
    await send("Target.closeTarget", { targetId: nextTab.targetId });
    await command("Page.bringToFront");
    await assertShell();
    if (path === "/workbench") {
      await command("Input.dispatchMouseEvent", { type: "mousePressed", button: "left", buttons: 1, modifiers: 2, clickCount: 1, ...point });
      await command("Input.dispatchMouseEvent", { type: "mouseReleased", button: "left", modifiers: 2, clickCount: 1, ...point });
      const modifiedTab = await until(async () => {
        const {targetInfos} = await send("Target.getTargets");
        return targetInfos.find(target => target.targetId !== targetId && target.url === new URL(path, url).href);
      });
      await send("Target.closeTarget", {targetId: modifiedTab.targetId});
      await command("Page.bringToFront");
      assert.equal(await inspect("location.pathname"), "/");
      await assertShell();
    }
    await until(() => inspect(`Boolean(document.querySelector(${JSON.stringify(homeLink(path))}))`));
    await clickPageLink(homeLink(path));
    await until(() => inspect(current));
    await assertShell();
    assert.ok(await inspect("document.querySelector('meta[name=description]').content.length > 36"));
    assert.ok(await inspect("document.querySelector('meta[property=\"og:title\"]').content === document.title"));
    for (const theme of ["dark", "light"]) {
      await chooseTheme(theme);
      await until(() => inspect("document.querySelector('.site').dataset.theme === " + JSON.stringify(theme)));
      for (const width of [360, 768, 1280, 1920]) await assertNoOverflow(width);
      await auditAccessibility(path + ", " + theme + ", 1920px");
    }
  }
  await open("/", routes[0][2]);
  await observeShell();
  await chooseTheme("dark");
  await until(() => inspect("document.querySelector('.site').dataset.theme === 'dark'"));
  for (let index = 0; index < 105; index++) {
    const [path, label, heading] = routes[(index + 1) % routes.length];
    await clickPageLink(homeLink(path));
    await until(() => inspect(documentMatches(path, label, heading)));
    await assertShell();
    assert.equal(await inspect("document.querySelector('.site').dataset.theme"), "dark");
  }
  console.log("Client routing passed 105 consecutive transitions in one document with stable header, footer and theme.");
  const rapidPaths = ["/docs", "/architecture", "/about"];
  await inspect(`(() => {
    for (const path of ${JSON.stringify(rapidPaths)})
      document.querySelector('#primary-navigation a[href="' + path + '"]').click();
  })()`);
  await until(() => inspect(documentMatches(...routes[6])));
  await assertShell();
  const rapidHistory = await command("Page.getNavigationHistory");
  assert.deepEqual(rapidHistory.entries.slice(rapidHistory.currentIndex - 2, rapidHistory.currentIndex + 1)
    .map(entry => new URL(entry.url).pathname), rapidPaths);
  await clickPageLink(homeLink("/about"));
  const unchangedHistory = await command("Page.getNavigationHistory");
  assert.equal(unchangedHistory.entries[unchangedHistory.currentIndex].id, rapidHistory.entries[rapidHistory.currentIndex].id);
  await inspect("history.back()");
  await until(() => inspect(documentMatches(...routes[5])));
  await assertShell();
  assert.equal(await inspect(`(() => {
    let prevented;
    document.addEventListener("click", event => {
      prevented = event.defaultPrevented;
      event.preventDefault();
    }, {once:true});
    document.querySelector('#primary-navigation .source-link').click();
    return prevented;
  })()`), false, "External links retain native handling");
  await verifyResponse("/wasm/sov_time_web_bg.wasm", 200, /^application\/wasm\b/);
  await verifyResponse("/bootstrap.js", 200, /^(?:text|application)\/javascript\b/);
  const css = await fetch(new URL("/workbench.css", url));
  assert.equal(css.status, 200);
  assert.ok(css.headers.get("content-type")?.startsWith("text/css"));
  await css.body.cancel();
  await verifyResponse("/healthz", 204);
  await verifyResponse("/missing-route", 404, /^text\/html\b/, true);
  for (const path of ["/wasm/absent.wasm", "/wasm/absent", "/brand/absent.svg", "/absent.js", "/absent.css"]) {
    await verifyResponse(path, 404);
  }
  console.log("Route matrix passed: seven routes, reload, Back/Forward, new tabs, queries, and missing assets.");
  await open("/", routes[0][2]);

  await chooseTheme("dark");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'dark'"));
  for (const width of [360, 768, 1280, 1920]) await assertNoOverflow(width);
  await viewport(1440);
  await screenshot("product-home.webp");
  if (demo) {
    for (let index = 0; index < 24; index += 1) {
      if (index % 6 === 0) await inspect("document.querySelector('[aria-label=\"Orbit left\"]').click()");
      await demoFrame();
    }
  }
  await auditAccessibility("home, dark");
  const markerStart = await inspect("document.querySelector('.processor-showcase .stage-marker').getAttribute('cx')");
  await inspect("document.querySelector('.scene-parts button:last-child').click()");
  await until(() => inspect("document.querySelector('.processor-showcase .scene-detail').textContent.includes('Trace output')"));
  assert.notEqual(await inspect("document.querySelector('.processor-showcase .stage-marker').getAttribute('cx')"), markerStart);
  await viewport(360);
  await command("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
  const demoButton = await inspect("(() => { const button = document.querySelector('#run-demo'); button.scrollIntoView({block:'center'}); const rect = button.getBoundingClientRect(); return {x: rect.left + rect.width / 2, y: rect.top + rect.height / 2}; })()");
  await command("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [demoButton] });
  await command("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await until(() => inspect("document.querySelectorAll('.demo-results [aria-label=\"Policy comparison\"] tbody tr').length === 3"));
  await assertNoOverflow(360);
  await command("Emulation.setTouchEmulationEnabled", { enabled: false });
  await viewport(1440);
  await inspect("Array.from(document.querySelectorAll('.demo-results [aria-label=\"Policy comparison\"] button')).find(button => button.textContent === 'RM').click()");
  await until(() => inspect("document.querySelector('.demo-results [role=status]')?.textContent.includes('Task 2 missed its deadline at tick 1.')"));
  await screenshot("home-live.webp", ".product-demo");
  await open("/examples", "Learn from a workload");
  await assertNoOverflow(360);
  await auditAccessibility("/examples");
  await viewport(1440);
  assert.ok(await inspect("document.querySelector('.site')?.dataset.theme === 'dark'"));
  await chooseTheme("light");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'light'"));
  assert.ok(await inspect("Boolean(document.querySelector('a[href=\"/workbench?example=maximum\"]'))"));
  await screenshot("examples.webp");
  await clickPageLink('a[href="/workbench?example=compare"]');
  await until(() => inspect("location.pathname === '/workbench' && document.querySelector('#policy')?.value === 'rm'"));
  await command("Page.reload");
  await until(() => inspect("document.querySelector('#policy')?.value === 'rm'"));
  const history = await command("Page.getNavigationHistory");
  await command("Page.navigateToHistoryEntry", { entryId: history.entries[history.currentIndex - 1].id });
  await until(() => inspect("location.pathname === '/examples' && document.querySelector('h1')?.textContent.includes('Learn from')"));
  for (const [path, heading] of [
    ["/algorithms", "Three policies"], ["/docs", "Run it"], ["/architecture", "Small boundaries"],
    ["/about", "An open engineering"], ["/missing-route", "Page not found"],
  ]) {
    await open(path, heading);
    await assertNoOverflow(360);
    if (path === "/architecture") {
      await inspect("Array.from(document.querySelectorAll('.component-map button')).find(button => button.querySelector('strong').textContent === 'Domain').click()");
      await until(() => inspect("document.querySelector('.component-detail').textContent.includes('Owns scheduling invariants')"));
    }
    if (path === "/docs") {
      const minimum = await inspect("Math.min(...Array.from(document.querySelectorAll('.prose li a'), link => link.getBoundingClientRect().height))");
      assert.ok(minimum >= 44, "Documentation quick links have at least 44-pixel targets");
    }
    if (path === "/algorithms") assert.ok(await inspect("['edf','rm','dm'].every(id => document.getElementById(id))"));
    if (path === "/about") assert.ok(await inspect("Boolean(document.querySelector('#collaboration a[href=\"https://github.com/Sovereign-Systems/sov-time/issues\"]'))"));
    await auditAccessibility(path);
    await viewport(1440);
    if (path === "/architecture") await screenshot("architecture-3d.webp");
    if (["/algorithms", "/docs", "/about"].includes(path)) await screenshot(path.slice(1) + ".webp");
  }
  await chooseTheme("system");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'system'"));
  await command("Emulation.setEmulatedMedia", { features: [
    { name: "prefers-color-scheme", value: "dark" },
    { name: "prefers-reduced-motion", value: "reduce" },
  ] });
  await until(() => inspect("getComputedStyle(document.querySelector('.site')).colorScheme === 'dark'"));
  assert.ok(await inspect("matchMedia('(prefers-reduced-motion: reduce)').matches"));
  await open("/workbench", "Scheduling workbench");
  assert.equal(await inspect("document.querySelector('[aria-label=\"Task color, row 2\"]').value"), "1");
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Schedulable')"));
  assert.ok(await inspect("document.querySelectorAll('tbody tr').length > 0"));
  assert.deepEqual(await inspect("Array.from(document.querySelectorAll('.result-facts dd'), item => item.textContent)"), ["2", "20", "20", "11", "15"]);

  const downloadDirectory = join(profile, "downloads");
  await send("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: downloadDirectory });
  await inspect("document.querySelector('a[download]').click()");
  const downloaded = await until(async () => {
    try {
      return await readFile(join(downloadDirectory, "sov-time-edf-20ticks.sov-time"), "utf8");
    } catch {
      return "";
    }
  });
  assert.equal(downloaded, "SOV-TIME,1\nedf,20,4096,4096,1024\n1,1,4,2\n2,1,5,5\n");
  const { root } = await command("DOM.getDocument");
  const { nodeId: importNode } = await command("DOM.querySelector", { nodeId: root.nodeId, selector: "#scenario-file" });
  const exportedPath = join(downloadDirectory, "sov-time-edf-20ticks.sov-time");
  await command("DOM.setFileInputFiles", { nodeId: importNode, files: [exportedPath] });
  await until(() => inspect("Boolean(document.querySelector('#apply-import'))"));
  assert.equal(await inspect("document.querySelector('#scenario-file').files.length"), 0);
  await inspect("Array.from(document.querySelectorAll('.import-preview button')).find(button => button.textContent === 'Cancel').click()");
  await until(() => inspect("document.querySelector('.import-preview') === null"));
  await command("DOM.setFileInputFiles", { nodeId: importNode, files: [exportedPath] });
  await until(() => inspect("Boolean(document.querySelector('#apply-import'))"));
  await inspect("document.querySelector('#apply-import').click()");
  await until(() => inspect("document.body.textContent.includes('Scenario imported.')"));
  assert.equal(await inspect("decodeURIComponent(document.querySelector('a[download]').getAttribute('href').split(',').slice(1).join(','))"), downloaded);

  const sendFile = async (content) => inspect(`(() => {
    const scenario = document.querySelector('#scenario-file');
    const files = new DataTransfer();
    const input = ${JSON.stringify(content)};
    files.items.add(new File([typeof input === "string" ? input : Uint8Array.from(input)], 'input.sov-time'));
    scenario.files = files.files;
    scenario.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  const loadFile = async (text) => {
    await sendFile(text);
    await until(() => inspect("Boolean(document.querySelector('#apply-import'))"));
    await inspect("document.querySelector('#apply-import').click()");
    await until(() => inspect("document.body.textContent.includes('Scenario imported.')"));
  };
  const setInput = (id, value) => inspect(`(() => {
    const input = document.getElementById(${JSON.stringify(id)});
    input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new Event("input", { bubbles: true }));
  })()`);
  await inspect("document.querySelector('#add-task').click()");
  await until(() => inspect("document.querySelectorAll('.task-row').length === 3"));
  await inspect("document.querySelector('[aria-label=\"Duplicate task row 1\"]').click()");
  await until(() => inspect("document.querySelectorAll('.task-row').length === 4"));
  assert.equal(await inspect("document.querySelector('#task-3-0').value"), "4");
  await setInput("task-3-0", "1");
  await until(() => inspect("document.querySelector('#task-3-0').getAttribute('aria-invalid') === 'true'"));
  assert.ok(await inspect("document.body.textContent.includes('Task ID must be unique.')"));
  for (const row of [4, 3]) {
    await inspect(`document.querySelector('[aria-label="Remove task row ${row}"]').click()`);
    await until(() => inspect(`document.querySelectorAll('.task-row').length === ${row - 1}`));
  }

  await loadFile("SOV-TIME,1\ndm,5,32,16,8\n7,2,5,4\n");
  await until(() => inspect("document.querySelector('#policy').value === 'dm' && document.querySelector('#task-0-0').value === '7'"));
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('[role=status]').textContent.includes('Completed through tick 5.')"));
  await loadFile("SOV-TIME,1\ndm,9,32,16,8\n4294967295,1,18446744073709551615,9007199254740993\n");
  assert.equal(await inspect("document.querySelector('#task-0-2').value"), "18446744073709551615");
  assert.equal(await inspect("document.querySelector('#task-0-3').value"), "9007199254740993");
  assert.ok(await inspect("decodeURIComponent(document.querySelector('a[download]').getAttribute('href')).includes('4294967295,1,18446744073709551615,9007199254740993')"));
  await sendFile(" ".repeat(65_537));
  await until(() => inspect("document.body.textContent.includes('Scenario file exceeds 65,536 bytes.')"));
  assert.equal(await inspect("document.querySelector('#policy').value"), "dm");
  await sendFile("SOV-TIME,99\n");
  await until(() => inspect("document.body.textContent.includes('Invalid scenario file')"));
  assert.equal(await inspect("document.querySelector('#policy').value"), "dm");
  const boundedHeader = "SOV-TIME,1\nedf,18446744073709551615,1048576,65536,16384\n";
  for (const [body, expectedCount] of [
    [boundedHeader.padEnd(65_535), 0],
    [boundedHeader.padEnd(65_536), 0],
    [boundedHeader + "\u00a0".repeat(Math.floor((65_536 - boundedHeader.length) / 2)), 0],
    ...[31, 32].map(count => [
      boundedHeader + Array.from({length: count}, (_, id) => `\n${id},1,4,4\n`).join(""),
      count,
    ]),
  ]) {
    await sendFile(body);
    await until(() => inspect(`document.querySelector('.import-preview p')?.textContent
      .includes(${JSON.stringify(`Horizon 18446744073709551615 · ${expectedCount} tasks`)})`));
    await inspect("Array.from(document.querySelectorAll('.import-preview button')).find(button => button.textContent === 'Cancel').click()");
    await until(() => inspect("!document.querySelector('.import-preview')"));
  }
  for (const [body, expected] of [
    [[255], "InvalidEncoding"],
    [boundedHeader + Array.from({length: 33}, (_, id) => `\n${id},1,4,4\n`).join(""), "TooManyTasks"],
    ["SOV-TIME,1\nedf,0,1048577,1,1\n0,1,1,1\n", "AnalysisBudget"],
    ["SOV-TIME,1\nedf,0,1,65537,1\n0,1,1,1\n", "StepBudget"],
    ["SOV-TIME,1\nedf,0,1,1,16385\n0,1,1,1\n", "TimelineCapacity"],
    ["SOV-TIME,1\nedf,18446744073709551616,1,1,1\n", "InvalidOptions"],
  ]) {
    await sendFile(body);
    await until(() => inspect(`document.body.textContent.includes(${JSON.stringify(expected)})`));
    assert.ok(await inspect("!document.querySelector('.import-preview')"));
    assert.equal(await inspect("document.querySelector('#task-0-2').value"), "18446744073709551615");
  }
  console.log("Browser codec boundaries passed for exact bytes, UTF-8, task limits and option caps.");
  const draftBeforeRead = await inspect("document.querySelector('a[download]').getAttribute('href')");
  await inspect(`(() => {
    const read = Blob.prototype.arrayBuffer;
    Blob.prototype.arrayBuffer = function () {
      Blob.prototype.arrayBuffer = read;
      return Promise.reject(new DOMException("Read unavailable", "NotReadableError"));
    };
  })()`);
  await sendFile(downloaded);
  await until(() => inspect("document.body.textContent.includes('Could not read the scenario file.')"));
  assert.ok(await inspect("!document.querySelector('#scenario-file').disabled && !document.querySelector('.import-preview')"));
  assert.equal(await inspect("document.querySelector('a[download]').getAttribute('href')"), draftBeforeRead);
  await sendFile(downloaded);
  await until(() => inspect("Boolean(document.querySelector('#apply-import'))"));
  await inspect("Array.from(document.querySelectorAll('.import-preview button')).find(button => button.textContent === 'Cancel').click()");
  await until(() => inspect("!document.querySelector('.import-preview')"));
  console.log("Browser file-read rejection preserved the draft and enabled retry.");

  const submitByKeyboard = async () => {
    await inspect("document.querySelector('button[type=submit]').focus()");
    await command("Input.dispatchKeyEvent", {
      type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r",
    });
    await command("Input.dispatchKeyEvent", {
      type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13,
    });
  };
  const clickNamed = (name) => inspect(`Array.from(document.querySelectorAll('button')).find(button => button.textContent.trim() === ${JSON.stringify(name)}).click()`);
  const selectValue = (selector, value) => inspect(`(() => {
    const field = document.querySelector(${JSON.stringify(selector)});
    field.value = ${JSON.stringify(value)};
    field.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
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

  await open("/workbench?example=compare", "Scheduling workbench");
  await inspect("document.querySelector('#compare').click()");
  await until(() => inspect("document.querySelectorAll('[aria-label=\"Policy comparison\"] tbody tr').length === 3"));
  assert.deepEqual(await inspect("Array.from(document.querySelectorAll('[aria-label=\"Policy comparison\"] tbody tr'), row => Array.from(row.cells, cell => cell.textContent.trim()))"), [
    ["EDF", "Schedulable", "Completed through tick 20.", "20", "6", "15"],
    ["RM", "Unschedulable", "Task 2 missed its deadline at tick 1.", "1", "0", "1"],
    ["DM", "Schedulable", "Completed through tick 20.", "20", "6", "15"],
  ]);
  await inspect("Array.from(document.querySelectorAll('[aria-label=\"Policy comparison\"] button')).find(button => button.textContent === 'RM').click()");
  await until(() => inspect("document.querySelector('[role=status]')?.textContent.includes('Task 2 missed its deadline at tick 1.')"));
  assert.ok(await inspect("document.querySelector('.plot-miss') !== null"));
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("document.querySelector('.trace-explorer')?.textContent.includes('Task 2 missed its deadline at tick 1.')"));
  assert.ok(await inspect("document.querySelector('.trace-explorer .note').textContent.startsWith('RM')"));
  assert.ok(await inspect("document.querySelectorAll('.trace-explorer polygon').length >= 6"));
  await setInput("trace-exact", "1");
  await inspect("Array.from(document.querySelectorAll('.trace-controls button')).find(button => button.textContent === 'Go to tick').click()");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '1'"));
  assert.ok(await inspect("document.querySelector('.trace-readout').textContent.includes('End of committed trace')"));
  assert.ok(await inspect("document.querySelector('#trace-next').disabled"));
  await inspect("document.querySelector('#trace-back').click()");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '0'"));
  assert.ok(await inspect("document.querySelector('#trace-back').disabled"));
  await inspect("document.querySelector('#trace-next').click()");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '1'"));
  await setInput("trace-exact", "2");
  await clickNamed("Go to tick");
  await until(() => inspect("document.querySelector('.trace-explorer [role=status]')?.textContent.includes('0 through 1')"));
  assert.equal(await inspect("document.querySelector('#trace-current').textContent"), "1");

  await inspect("Array.from(document.querySelectorAll('[aria-label=\"Policy comparison\"] button')).find(button => button.textContent === 'DM').click()");
  await until(() => inspect("document.querySelector('[role=status]')?.textContent.includes('Schedulable')"));
  await inspect("document.querySelector('[aria-label=\"Zoom in\"]').click()");
  await until(() => inspect("document.querySelector('.plot-zoom-2') !== null"));
  await inspect("document.querySelector('.plot-segment').focus()");
  assert.ok(await inspect("document.querySelector('.selection-details').textContent.includes('tick')"));
  await chooseTheme("dark");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'dark'"));
  await viewport(1440, 1420);
  await screenshot("workbench.webp");
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("document.querySelector('#trace-current')?.textContent === '0'"));
  assert.ok(await inspect("document.querySelector('.trace-explorer .note').textContent.startsWith('DM')"));
  const fullscreen = async () => {
    assert.ok(await inspect("document.fullscreenEnabled"));
    await inspect("document.querySelector('#trace-fullscreen').focus()");
    await command("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r" });
    await command("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
  };
  const fullscreenEnabled = await inspect("document.fullscreenEnabled");
  if (process.env.SOV_TIME_REQUIRE_FULLSCREEN === "1") assert.ok(fullscreenEnabled);
  if (fullscreenEnabled) {
    await command("Emulation.clearDeviceMetricsOverride");
    await fullscreen();
    const fullscreenState = await until(() => inspect("document.fullscreenElement?.id === 'trace-explorer' ? 'native' : document.querySelector('.trace-explorer [role=status]')?.textContent.includes('fullscreen') ? 'unavailable' : ''"));
    if (process.env.SOV_TIME_REQUIRE_FULLSCREEN === "1") assert.equal(fullscreenState, "native");
    if (fullscreenState === "native") {
      await fullscreen();
      await until(() => inspect("document.fullscreenElement === null"));
    } else {
      assert.ok(await inspect("document.querySelector('.trace-explorer').dataset.expanded === 'true' && Boolean(document.querySelector('#trace-exact') && document.querySelector('.plot-segment'))"));
    }
    console.log("Browser fullscreen result:", fullscreenState);
    await viewport(1440, 1420);
    if (fullscreenState === "unavailable") {
      await fullscreen();
      await until(() => inspect("document.querySelector('.trace-explorer').dataset.expanded === 'false' && document.querySelector('#trace-current')?.textContent === '0'"));
    }
  } else {
    await inspect("document.querySelector('#trace-fullscreen').click()");
    await until(() => inspect("document.querySelector('.trace-explorer').dataset.expanded === 'true'"));
    await inspect("document.querySelector('#trace-fullscreen').click()");
    await until(() => inspect("document.querySelector('.trace-explorer').dataset.expanded === 'false'"));
  }
  await setInput("trace-exact", "1");
  await inspect("Array.from(document.querySelectorAll('.trace-controls button')).find(button => button.textContent === 'Go to tick').click()");
  await until(() => inspect("document.querySelector('#trace-current')?.textContent === '1'"));
  assert.ok(await inspect("document.querySelector('.trace-readout').textContent.includes('Task 1')"));
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("Number(document.querySelector('#trace-current')?.textContent) > 1"));
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("document.querySelector('#trace-play')?.textContent === 'Play'"));
  const paused = await inspect("document.querySelector('#trace-current').textContent");
  await delay(320);
  assert.equal(await inspect("document.querySelector('#trace-current').textContent"), paused);
  await inspect("Array.from(document.querySelectorAll('.trace-controls button')).find(button => button.textContent === 'Restart').click()");
  await until(() => inspect("document.querySelector('#trace-current')?.textContent === '0'"));
  await viewport(1440, 950);
  await setInput("trace-exact", "");
  await screenshot("workbench-3d.webp", ".trace-explorer");
  if (demo) {
    await inspect("document.querySelector('#trace-play').click()");
    for (let index = 0; index < 36; index += 1) {
      await demoFrame();
      await delay(92);
    }
  }
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("!document.querySelector('.trace-explorer') && Boolean(document.querySelector('.plot-segment'))"));
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("document.querySelector('#trace-current')?.textContent === '0'"));
  assert.equal(await inspect("document.querySelector('#trace-play').textContent"), "Play");
  await setInput("trace-range", "500");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '10'"));
  await selectValue('[aria-label="Playback speed"]', "20");
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("Number(document.querySelector('#trace-current').textContent) >= 12"));
  await inspect("document.querySelector('#trace-play').click()");
  await assertNoOverflow(360);
  await auditAccessibility("3D playback, dark mobile");
  // Observe the real registrations while triggering the visibility event deterministically.
  await inspect(`(() => {
    const set = window.setInterval.bind(window);
    const clear = window.clearInterval.bind(window);
    window.traceTimers = new Set();
    window.setInterval = (callback, ms) => {
      const id = set(callback, ms);
      if (ms === 100) window.traceTimers.add(id);
      return id;
    };
    window.clearInterval = id => { window.traceTimers.delete(id); clear(id); };
    window.traceVisibility = new Set();
    const add = document.addEventListener.bind(document);
    const remove = document.removeEventListener.bind(document);
    document.addEventListener = (type, callback, options) => {
      if (type === "visibilitychange") window.traceVisibility.add(callback);
      return add(type, callback, options);
    };
    document.removeEventListener = (type, callback, options) => {
      if (type === "visibilitychange") window.traceVisibility.delete(callback);
      return remove(type, callback, options);
    };
  })()`);
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("window.traceTimers.size === 1"));
  const hiddenAt = await inspect("(() => { Object.defineProperty(document, 'hidden', { configurable:true, value:true }); document.dispatchEvent(new Event('visibilitychange')); return document.querySelector('#trace-current').textContent; })()");
  await until(() => inspect("window.traceTimers.size === 0 && document.querySelector('.trace-state').textContent === 'Paused'"));
  await delay(280);
  assert.equal(await inspect("document.querySelector('#trace-current').textContent"), hiddenAt);
  await inspect("delete document.hidden");
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("window.traceTimers.size === 1"));
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("window.traceTimers.size === 0 && document.querySelector('.trace-explorer') === null"));
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("document.querySelector('#trace-current')?.textContent === '0'"));
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("window.traceTimers.size === 1"));
  await inspect("Array.from(document.querySelectorAll('[aria-label=\"Policy comparison\"] button')).find(button => button.textContent === 'RM').click()");
  await until(() => inspect("window.traceTimers.size === 0 && document.querySelector('.trace-explorer') === null"));
  await inspect("Array.from(document.querySelectorAll('[aria-label=\"Policy comparison\"] button')).find(button => button.textContent === 'DM').click()");
  await until(() => inspect("document.querySelector('.proof-outcome h3').textContent === 'DM analysis'"));

  await auditAccessibility("comparison workbench, dark");
  await viewport(360, 940);
  await screenshot("workbench-mobile.webp");
  await chooseTheme("light");
  await until(() => inspect("document.querySelector('.site')?.dataset.theme === 'light'"));
  await auditAccessibility("comparison workbench, light mobile");
  await viewport(1280);

  const rows = Array.from({ length: 32 }, (_, index) => `${index + 1},1,128,128`).join("\n");
  await loadFile(`SOV-TIME,1\nedf,1024,1048576,65536,16384\n${rows}\n`);
  assert.ok(await inspect("document.querySelector('#add-task').disabled"));
  const started = performance.now();
  await submitByKeyboard();
  await until(() => inspect("document.querySelectorAll('.plot-segment').length === 50"));
  console.log(`Maximum-cardinality scenario, keyboard submit to first plotted page: ${(performance.now() - started).toFixed(1)} ms`);
  const spatialStart = performance.now();
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("document.querySelectorAll('.trace-explorer polygon').length >= 100"));
  console.log(`Maximum-cardinality scenario, opening the 3D window: ${(performance.now() - spatialStart).toFixed(1)} ms`);
  assert.ok(await inspect("document.querySelectorAll('.trace-explorer polygon').length <= 162"));
  await inspect("Array.from(document.querySelectorAll('.trace-controls button')).find(button => button.textContent === 'Next 3D window').click()");
  await until(() => inspect("Number(document.querySelector('#trace-current')?.textContent) > 0"));
  await inspect("document.querySelector('#spatial-toggle').click()");

  await inspect("Array.from(document.querySelectorAll('button')).find(button => button.textContent === 'Next segments').click()");
  await until(() => inspect("!Array.from(document.querySelectorAll('button')).find(button => button.textContent === 'Previous segments').disabled"));
  for (const width of [360, 768, 1280, 1920]) await assertNoOverflow(width);

  await inspect("document.querySelector('#raw-editor').open = true");
  await setInput("tasks", "not a task");
  await inspect("document.querySelector('#apply-raw').click()");
  await until(() => inspect("document.querySelector('#editor-message').textContent.includes('Row 1 requires')"));
  assert.equal(await inspect("document.querySelectorAll('.task-row').length"), 32);

  await loadFile("SOV-TIME,1\nedf,10000001,1048576,65536,16384\n1,1,2,2\n2,5000000,10000001,10000000\n");
  const boundedStart = performance.now();
  await submitByKeyboard();
  await until(() => inspect("document.querySelector('[role=status]')?.textContent.includes('Inconclusive')"));
  console.log(`Maximum-budget example, keyboard submit to bounded verdict: ${(performance.now() - boundedStart).toFixed(1)} ms`);

  await loadFile("SOV-TIME,1\nedf,18446744073709551615,16,16,16\n1,1,18446744073709551615,18446744073709551615\n");
  await submitByKeyboard();
  await until(() => inspect("document.querySelector('[role=status]')?.textContent.includes('Completed through tick 18446744073709551615.')"));
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("document.querySelector('#trace-exact') !== null"));
  await setInput("trace-exact", "9007199254740993");
  await clickNamed("Go to tick");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '9007199254740993'"));
  assert.ok(await inspect("document.querySelector('.trace-readout').textContent.includes('Idle')"));
  await inspect("document.querySelector('#trace-next').click()");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '9007199254740994'"));
  await inspect("document.querySelector('#trace-back').click()");
  await until(() => inspect("document.querySelector('#trace-current').textContent === '9007199254740993'"));
  assert.ok(await inspect("document.querySelector('.result-facts').textContent.includes('18446744073709551614')"));

  await loadFile("SOV-TIME,1\ndm,5,32,16,8\n7,2,5,4\n8,1,7,7\n");
  await clickNamed("Clear tasks");
  await until(() => inspect("Boolean(document.querySelector('[aria-label=\"Confirm clearing tasks\"]'))"));
  assert.equal(await inspect("document.querySelectorAll('.task-row').length"), 2);
  await clickNamed("Keep tasks");
  await until(() => inspect("!document.querySelector('[aria-label=\"Confirm clearing tasks\"]')"));
  assert.equal(await inspect("document.querySelectorAll('.task-row').length"), 2);
  await clickNamed("Clear tasks");
  await until(() => inspect("Boolean(document.querySelector('[aria-label=\"Confirm clearing tasks\"]'))"));
  await clickNamed("Clear all tasks");
  await until(() => inspect("document.querySelectorAll('.task-row').length === 0"));
  await clickNamed("Reset");
  await until(() => inspect("document.querySelectorAll('.task-row').length === 2"));
  await selectValue("#example-picker", "exact");
  await until(() => inspect("document.querySelector('#horizon').value === '2'"));
  await selectValue('[aria-label="Task color, row 1"]', "5");
  await inspect("document.querySelector('button[type=submit]').click()");
  await until(() => inspect("document.querySelector('.plot-segment')?.getAttribute('fill') === '#818cf8'"));

  for (const [example, analysis, simulation] of [
    ["proof-budget", "Inconclusive", "Completed through tick 20."],
    ["trace-capacity", "Schedulable", "Timeline filled after 1 segment at tick 1."],
    ["maximum", "Schedulable", "Completed through tick 64."],
  ]) {
    await selectValue("#example-picker", example);
    await until(() => inspect("document.querySelector('[role=status]')?.textContent.includes('Run the scenario')"));
    await submitByKeyboard();
    await until(() => inspect("document.querySelector('.run-summary')?.textContent.includes(" + JSON.stringify(simulation) + ")"));
    assert.equal(await inspect("document.querySelector('.verdict').textContent"), analysis);
  }

  await observeShell();
  await clickPageLink('.workbench-heading a[href="/examples"]');
  await until(() => inspect(documentMatches(...routes[3])));
  await assertShell();
  const fixtures = await inspect("Array.from(document.querySelectorAll('.example'), card => ({url:card.querySelector('a').getAttribute('href'), scenario:card.querySelector('pre').textContent.trim()}))");
  assert.ok(fixtures.length >= 13);
  for (const { url: fixtureUrl, scenario } of fixtures) {
    await clickPageLink(`a[href=${JSON.stringify(fixtureUrl)}]`);
    await until(() => inspect("location.pathname + location.search === " + JSON.stringify(fixtureUrl) + " && document.querySelector('#policy') !== null"));
    const [, options, ...tasks] = scenario.split("\n");
    const actual = await inspect("({ options: ['#policy','#horizon','#bound-1','#bound-2','#bound-3'].map(id=>document.querySelector(id).value).join(','), tasks: Array.from(document.querySelectorAll('.task-fields'), row=>Array.from(row.querySelectorAll('input'),field=>field.value).join(',')) })");
    assert.deepEqual(actual, { options, tasks }, fixtureUrl);
    await assertShell();
    await clickPageLink('.workbench-heading a[href="/examples"]');
    await until(() => inspect(documentMatches(...routes[3])));
  }

  await clickPageLink('.example [href="/workbench?example=compare"]');
  await until(() => inspect("document.querySelector('#policy')?.value === 'rm'"));
  await inspect("document.querySelector('#compare').click()");
  await until(() => inspect("Boolean(document.querySelector('#spatial-toggle'))"));
  await inspect(`(() => {
    Object.defineProperty(document, "fullscreenEnabled", {configurable: true, value: true});
    window.fullscreenDeadlines = new Set();
    const set = window.setTimeout.bind(window);
    const clear = window.clearTimeout.bind(window);
    window.setTimeout = (callback, ms, ...args) => {
      const id = set(callback, ms, ...args);
      if (ms === 2000) window.fullscreenDeadlines.add(id);
      return id;
    };
    window.clearTimeout = id => { window.fullscreenDeadlines.delete(id); clear(id); };
  })()`);
  await inspect("document.querySelector('#spatial-toggle').click()");
  await until(() => inspect("Boolean(document.querySelector('#trace-play'))"));
  await inspect("document.querySelector('#trace-play').click()");
  await until(() => inspect("traceTimers.size === 1 && traceVisibility.size === 1"));
  await inspect(`(() => {
    document.getElementById("trace-explorer").requestFullscreen = () => new Promise(() => {});
    document.getElementById("trace-fullscreen").click();
  })()`);
  await until(() => inspect("fullscreenDeadlines.size === 1"));
  await clickPageLink('.site-footer a[href="/about"]');
  await until(() => inspect(documentMatches(...routes[6])));
  await assertShell();
  assert.ok(await inspect("traceTimers.size === 0 && traceVisibility.size === 0 && fullscreenDeadlines.size === 0 && document.fullscreenElement === null"));
  await inspect("delete document.fullscreenEnabled");
  await inspect("history.back()");
  await until(() => inspect("location.search === '?example=compare' && document.querySelector('#policy')?.value === 'rm'"));
  assert.ok(await inspect("!document.querySelector('.run-summary') && !document.querySelector('.trace-explorer')"));
  await assertShell();
  console.log("Leaving Workbench removed the playback timer, visibility listener and pending fullscreen timeout. Back restored a fresh URL-selected draft.");
  await inspect(`(() => {
    const link = document.createElement("a");
    link.href = "/workbench?example=basic";
    document.querySelector("#content").append(link);
    link.click();
    link.remove();
  })()`);
  await until(() => inspect("location.search === '?example=basic' && document.querySelector('#policy')?.value === 'edf'"));
  assert.ok(await inspect("!document.querySelector('.run-summary')"));
  await inspect("history.back()");
  await until(() => inspect("location.search === '?example=compare' && document.querySelector('#policy')?.value === 'rm'"));
  await assertShell();

  for (const [fromPath, fromLabel, fromHeading] of routes) {
    await clickPageLink(homeLink(fromPath));
    await until(() => inspect(documentMatches(fromPath, fromLabel, fromHeading)));
    const destinations = await inspect(`Array.from(new Set(Array.from(document.querySelectorAll("main a[href^='/']"),
      link => link.getAttribute("href")).filter(href => !href.startsWith("//"))))`);
    for (const destination of destinations) {
      const target = new URL(destination, url);
      const route = routes.find(([path]) => path === target.pathname);
      assert.ok(route, destination);
      await clickPageLink(`main a[href=${JSON.stringify(destination)}]`);
      await until(() => inspect(`location.href === ${JSON.stringify(target.href)} && (${documentMatches(...route)})`));
      await assertShell();
      await clickPageLink(homeLink(fromPath));
      await until(() => inspect(documentMatches(fromPath, fromLabel, fromHeading)));
    }
  }
  await clickPageLink(".header-launch");
  await until(() => inspect(documentMatches(...routes[1])));
  await clickPageLink('.site-footer a[href="/architecture"]');
  await until(() => inspect(documentMatches(...routes[5])));
  await clickPageLink(".site-footer .wordmark");
  await until(() => inspect(documentMatches(...routes[0])));
  await assertShell();
  console.log("Internal calls to action, example destinations, header launch and footer links preserved the same document.");

  await viewport(360);
  await inspect("document.querySelector('#mobile-menu').click()");
  await until(() => inspect("document.querySelector('#mobile-menu').getAttribute('aria-expanded') === 'true'"));
  await inspect("document.querySelector('#primary-navigation a[href=\"/docs\"]').focus()");
  await key("Enter", 13, "\r");
  await until(() => inspect(documentMatches(...routes[4])));
  await until(() => inspect("document.activeElement.id === 'content' && document.querySelector('#mobile-menu').getAttribute('aria-expanded') === 'false'"));
  await assertShell();
  await clickPageLink('header .wordmark');
  await until(() => inspect(documentMatches(...routes[0])));
  await clickPageLink('a[href="/about#collaboration"]');
  await until(() => inspect("location.hash === '#collaboration' && !!document.querySelector('#collaboration')"));
  await assertShell();
  await until(() => inspect("(() => { const target = document.querySelector('#collaboration').getBoundingClientRect(); return window.scrollY > 0 && target.top >= document.querySelector('.site-header').offsetHeight && target.top < innerHeight; })()"));
  await clickPageLink('header .wordmark');
  await until(() => inspect(documentMatches(...routes[0])));
  await open("/about#collaboration", "An open engineering");
  await until(() => inspect("(() => { const target = document.querySelector('#collaboration').getBoundingClientRect(); return window.scrollY > 0 && target.top >= document.querySelector('.site-header').offsetHeight && target.top < innerHeight; })()"));

  for (const [asset, heading] of [
    ["/bootstrap.js", "Loading SOV-TIME"],
    ["/wasm/sov_time_web.js", "The workbench could not start"],
    ["/wasm/sov_time_web_bg.wasm", "The workbench could not start"],
  ]) {
    const destination = new URL(`/workbench?startup=${encodeURIComponent(asset)}`, url).href;
    await command("Network.enable");
    await command("Network.setCacheDisabled", {cacheDisabled: true});
    await command("Fetch.enable", {patterns: [{urlPattern: new URL(asset, url).href}]});
    let blocked;
    const request = new Promise((accept) => { blocked = accept; });
    interception = blocked;
    await command("Page.navigate", {url: destination});
    const requestId = await until(async () => Promise.race([request, delay(100, null)]));
    await command("Fetch.failRequest", {requestId, errorReason: "Failed"});
    await until(() => inspect(`location.href === ${JSON.stringify(destination)}
      && document.querySelector("#startup-title")?.textContent === ${JSON.stringify(heading)}
      && !!document.querySelector("#startup-shell a[href]")
      && !document.querySelector("#main .site")`));
    if (asset === "/wasm/sov_time_web.js") await screenshot("startup-recovery", "#startup-shell");
    await command("Fetch.disable");
    interception = undefined;
    console.log(`Startup recovery verified for a blocked ${asset} request.`);
  }
  await command("Fetch.enable", {patterns: [{urlPattern: new URL("/wasm/sov_time_web.js", url).href}]});
  let mountRequest;
  const interceptedMount = new Promise(accept => { mountRequest = accept; });
  interception = mountRequest;
  await command("Page.navigate", {url: new URL("/workbench?startup=mount-failure", url).href});
  const requestId = await until(async () => Promise.race([interceptedMount, delay(100, null)]));
  const module = `export default async function () {
    setTimeout(() => { throw new Error(${JSON.stringify(mountFailure)}); }, 0);
  }`;
  await command("Fetch.fulfillRequest", {
    requestId, responseCode: 200, responseHeaders: [{name: "content-type", value: "text/javascript"}],
    body: Buffer.from(module).toString("base64"),
  });
  await until(() => inspect("location.search === '?startup=mount-failure' && document.querySelector('#startup-title')?.textContent === 'The workbench could not start'"));
  assert.equal(mountFailuresObserved, 1);
  await command("Fetch.disable");
  interception = undefined;
  console.log("Startup recovery verified when the application reports an asynchronous mount failure.");
  await open("/workbench?example=compare", "Scheduling workbench");
  await inspect('localStorage.setItem("sov-time.theme", "unsupported-theme-value")');
  assert.equal(await inspect('localStorage.getItem("sov-time.theme")'), "unsupported-theme-value");
  await open("/?theme=invalid", "Deterministic real-time scheduling");
  assert.equal(await inspect("document.querySelector('.site').dataset.theme"), "system");
  const {identifier: denyStorage} = await command("Page.addScriptToEvaluateOnNewDocument", {
    source: `Object.defineProperty(window, "localStorage", {
      get() { throw new DOMException("Storage disabled", "SecurityError"); }
    });`,
  });
  await open("/?theme=denied", "Deterministic real-time scheduling");
  assert.ok(await inspect(`(() => {
    try { void window.localStorage; } catch (error) { return error.name === "SecurityError"; }
    return false;
  })()`));
  assert.equal(await inspect("document.querySelector('.site').dataset.theme"), "system");
  await chooseTheme("light");
  await until(() => inspect("document.querySelector('.site').dataset.theme === 'light'"));
  await command("Page.removeScriptToEvaluateOnNewDocument", {identifier: denyStorage});
  console.log("The system theme remains available after invalid or denied preference storage.");
  assert.deepEqual(runtimeErrors, []);
} catch (error) {
  browserFailure = { error };
  if (browserLog) process.stderr.write(browserLog + "\n");
} finally {
  await finalizeAccessibility({
    receipts: accessibilityReceipts, toolSha256: axeSha256, toolVersion: axeVersion,
    failure: browserFailure,
    writeSummary: summary => writeFile(join(accessibilityDirectory, "summary.json"),
      JSON.stringify(summary, null, 2) + "\n"),
    cleanup: async () => {
      requests.destroy();
      responses.destroy();
      chrome.kill();
      await new Promise((resolve) => server.close(resolve));
      await rm(profile, { recursive: true, force: true, maxRetries: 4, retryDelay: 100 });
    },
    reportSecondary: phase => process.stderr.write(
      "Accessibility " + phase + " also failed; preserving the primary failure.\n"),
  });
}
process.stdout.write("Browser smoke passed: routes, themes, task editing, exact files, policies, comparison, timeline, keyboard and four viewport widths.\n");
