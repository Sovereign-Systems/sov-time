import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createStaticServer } from "./serve-web.mjs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const dist = resolve(process.argv[2] ?? ".local/web-dist");
const server = createStaticServer(dist);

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
  await command("Page.bringToFront");
  await command("Runtime.enable");
  const url = process.env.SOV_TIME_URL ?? `http://127.0.0.1:${server.address().port}/`;
  const open = async (path, heading) => {
    await command("Page.navigate", { url: new URL(path, url).href });
    await until(() => inspect(`document.querySelector("h1")?.textContent.includes(${JSON.stringify(heading)})`));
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
  const homeLink = (path) => `nav a[href=${JSON.stringify(path)}]`;
  const documentMatches = (path, label, heading) => `
    location.pathname.replace(/\\/$/, '') === ${JSON.stringify(path === "/" ? "" : path)} &&
    document.title === ${JSON.stringify(`${label} | SOV-TIME`)} &&
    document.querySelector('h1')?.textContent.includes(${JSON.stringify(heading)}) &&
    Array.from(document.querySelectorAll('nav [aria-current="page"]'), link => link.getAttribute('href')).join() === ${JSON.stringify(path)} &&
    performance.getEntriesByType('resource').some(entry => entry.name.endsWith('/wasm/sov_time_web_bg.wasm'))
  `;
  const auditAccessibility = async (page) => {
    if (!process.env.SOV_TIME_AXE) return;
    const code = await readFile(process.env.SOV_TIME_AXE, "utf8");
    const injected = await command("Runtime.evaluate", { expression: code });
    assert.equal(injected.exceptionDetails, undefined);
    const report = await inspect(`(async () => {
      const report = await axe.run(document, { runOnly: { type: "tag",
        values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } });
      return { passed: report.passes.length, incomplete: report.incomplete.map(rule => [rule.id, rule.nodes.map(node => node.target)]),
        violations: report.violations.map(rule => [rule.id, rule.nodes.map(node => node.target)]) };
    })()`);
    console.log(`Accessibility audit ${page}: ${JSON.stringify(report)}`);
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
    const start = await command("Page.getNavigationHistory");
    const back = start.entries[start.currentIndex].id;
    await inspect(`document.querySelector(${JSON.stringify(homeLink(path))}).click()`);
    await until(() => inspect(current));
    const after = await command("Page.getNavigationHistory");
    const forward = after.entries[after.currentIndex].id;
    await command("Page.navigateToHistoryEntry", { entryId: back });
    await until(() => inspect(other));
    await command("Page.navigateToHistoryEntry", { entryId: forward });
    await until(() => inspect(current));

    await open("/", routes[0][2]);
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
    await inspect(`document.querySelector(${JSON.stringify(homeLink(path))}).click()`);
    await until(() => inspect(current));
    assert.ok(await inspect("document.querySelector('meta[name=description]').content.length > 36"));
    assert.ok(await inspect("document.querySelector('meta[property=\"og:title\"]').content === document.title"));
    for (const theme of ["dark", "light"]) {
      await chooseTheme(theme);
      await until(() => inspect("document.querySelector('.site').dataset.theme === " + JSON.stringify(theme)));
      for (const width of [360, 768, 1280, 1920]) await assertNoOverflow(width);
      await auditAccessibility(path + ", " + theme + ", 1920px");
    }
  }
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

  const sendFile = async (text) => inspect(`(() => {
    const scenario = document.querySelector('#scenario-file');
    const files = new DataTransfer();
    files.items.add(new File([${JSON.stringify(text)}], 'input.sov-time'));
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
  await inspect("(() => { const set = window.setInterval.bind(window); const clear = window.clearInterval.bind(window); window.traceTimers = new Set(); window.setInterval = (callback, ms) => { const id = set(callback, ms); if (ms === 100) window.traceTimers.add(id); return id; }; window.clearInterval = id => { window.traceTimers.delete(id); clear(id); }; })()");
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

  await open("/examples", "Learn from a workload");
  const fixtures = await inspect("Array.from(document.querySelectorAll('.example'), card => ({url:card.querySelector('a').getAttribute('href'), scenario:card.querySelector('pre').textContent.trim()}))");
  assert.ok(fixtures.length >= 13);
  for (const { url: fixtureUrl, scenario } of fixtures) {
    await inspect("document.querySelector('a[href=\"' + " + JSON.stringify(fixtureUrl) + " + '\"]').click()");
    await until(() => inspect("location.pathname + location.search === " + JSON.stringify(fixtureUrl) + " && document.querySelector('#policy') !== null"));
    const [, options, ...tasks] = scenario.split("\n");
    const actual = await inspect("({ options: ['#policy','#horizon','#bound-1','#bound-2','#bound-3'].map(id=>document.querySelector(id).value).join(','), tasks: Array.from(document.querySelectorAll('.task-fields'), row=>Array.from(row.querySelectorAll('input'),field=>field.value).join(',')) })");
    assert.deepEqual(actual, { options, tasks }, fixtureUrl);
    await open("/examples", "Learn from a workload");
  }

  await viewport(360);
  await open("/about#collaboration", "An open engineering");
  await until(() => inspect("(() => { const target = document.querySelector('#collaboration').getBoundingClientRect(); return window.scrollY > 0 && target.top >= document.querySelector('.site-header').offsetHeight && target.top < innerHeight; })()"));

  assert.deepEqual(runtimeErrors, []);
  process.stdout.write("Browser smoke passed: routes, themes, task editing, exact files, policies, comparison, timeline, keyboard and four viewport widths.\n");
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
