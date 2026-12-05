// Startup owns one observer and one slow-load timer until mount or failure.
// Keep the static recovery shell visible even when this module cannot load.
const root = document.getElementById("main");
const shell = document.getElementById("startup-shell");
const title = document.getElementById("startup-title");
const message = document.getElementById("startup-message");
let observer;
let slowLoadTimer;
let initialized = false;
let finished = false;

function cleanup() {
  observer?.disconnect();
  observer = undefined;
  clearTimeout(slowLoadTimer);
  slowLoadTimer = undefined;
  window.removeEventListener("error", fail);
  window.removeEventListener("unhandledrejection", fail);
}

function fail() {
  if (finished) return;
  finished = true;
  cleanup();
  root?.replaceChildren();
  if (title) title.textContent = "The workbench could not start";
  if (message) {
    message.setAttribute("role", "alert");
    message.setAttribute("aria-live", "assertive");
    message.textContent = "Reload this page to try again. If the problem continues, check your connection and try a supported browser.";
  }
}

function finishIfMounted() {
  if (finished || !initialized || !root?.querySelector(".site")) return;
  finished = true;
  cleanup();
  shell?.remove();
}

async function start() {
  try {
    if (!root || !shell || !title || !message) throw new Error("Startup shell missing");
    if (typeof WebAssembly === "undefined") throw new Error("WebAssembly unavailable");
    // Some renderer failures are reported asynchronously after initialization.
    // Stop watching as soon as the app mounts so route errors stay visible.
    window.addEventListener("error", fail);
    window.addEventListener("unhandledrejection", fail);
    observer = new MutationObserver(finishIfMounted);
    observer.observe(root, { childList: true, subtree: true });
    slowLoadTimer = setTimeout(() => {
      if (!finished && message) {
        message.textContent = "Loading is taking longer than expected. You can keep waiting or reload this page.";
      }
    }, 30_000);
    // A static import would fail before this recovery boundary can execute.
    const { default: initialize } = await import("./wasm/sov_time_web.js");
    await initialize();
    initialized = true;
    finishIfMounted();
  } catch {
    fail();
  }
}

void start();
