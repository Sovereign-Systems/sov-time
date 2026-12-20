import { realpathSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join, resolve } from "node:path";

const assets = new Map([
  ["/", ["index.html", "text/html"]],
  ["/index.html", ["index.html", "text/html"]],
  ["/brand/banner.svg", ["brand/banner.svg", "image/svg+xml"]],
  ["/brand/mark.svg", ["brand/mark.svg", "image/svg+xml"]],
  ["/brand/strucera-mark.svg", ["brand/strucera-mark.svg", "image/svg+xml"]],
  ["/brand/schedule.svg", ["brand/schedule.svg", "image/svg+xml"]],
  ["/brand/social.png", ["brand/social.png", "image/png"]],
  ["/manifest.webmanifest", ["manifest.webmanifest", "application/manifest+json"]],
  ["/bootstrap.js", ["bootstrap.js", "text/javascript"]],
  ["/workbench.css", ["workbench.css", "text/css"]],
  ["/wasm/sov_time_web.js", ["wasm/sov_time_web.js", "text/javascript"]],
  ["/wasm/sov_time_web_bg.wasm", ["wasm/sov_time_web_bg.wasm", "application/wasm"]],
]);
const securityHeaders = {
  "x-content-type-options": "nosniff",
  "referrer-policy": "no-referrer",
  "content-security-policy": "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; manifest-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
};

// Serve the same product route and asset boundaries as the delivery image.
export function createStaticServer(directory) {
  // Pin one immutable generation for this server lifetime.
  const dist = realpathSync(resolve(directory));
  return createServer(async (request, response) => {
    for (const [name, value] of Object.entries(securityHeaders)) response.setHeader(name, value);
    if (request.method !== "GET" && request.method !== "HEAD") {
      response.writeHead(405, { allow: "GET, HEAD" }).end();
      return;
    }
    let resource;
    try {
      resource = new URL(request.url, "http://localhost").pathname;
    } catch {
      response.writeHead(400).end();
      return;
    }
    if (resource === "/healthz") {
      response.writeHead(204).end();
      return;
    }
    const route = /^\/(?:workbench|algorithms|examples|docs|architecture|about)\/?$/.test(resource);
    const snippet = /^\/wasm\/snippets\/(?:[\w-]+\/)+[\w-]+\.js$/.test(resource)
      ? [resource.slice(1), "text/javascript"]
      : undefined;
    const staticPath = resource.includes(".") || /^\/(?:wasm|brand)(?:\/|$)/.test(resource);
    const fallback = route || !staticPath;
    const asset = assets.get(resource) ?? snippet ?? (fallback ? assets.get("/") : undefined);
    if (!asset) {
      response.writeHead(404).end();
      return;
    }
    try {
      const body = await readFile(join(dist, asset[0]));
      response.writeHead(assets.has(resource) || snippet || route ? 200 : 404, { "content-type": asset[1] }).end(body);
    } catch (error) {
      const missing = error.code === "ENOENT" || error.code === "ENOTDIR" || error.code === "EISDIR";
      response.writeHead(missing ? 404 : 500).end();
    }
  });
}

if (import.meta.main) {
  const requestedPort = process.argv[3] ?? "3000";
  const port = Number(requestedPort);
  if (!/^\d{1,5}$/.test(requestedPort) || port > 65535) {
    console.error("Provide a port between 0 and 65535.");
    process.exitCode = 2;
  } else {
    const server = createStaticServer(process.argv[2] ?? ".local/web-dist");
    server.once("error", (error) => {
      console.error(error.code === "EADDRINUSE"
        ? `Port ${port} is already in use. Pass a different port or use 0 to choose a free port.`
        : `Could not start the loopback server (${error.code ?? "unknown error"}).`);
      process.exitCode = 1;
    });
    for (const signal of ["SIGINT", "SIGTERM"]) process.once(signal, () => server.close());
    server.listen(port, "127.0.0.1", () => {
      console.log(`SOV-TIME available at http://127.0.0.1:${server.address().port}/`);
    });
  }
}
