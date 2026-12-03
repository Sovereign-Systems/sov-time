import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join, resolve } from "node:path";

const assets = new Map([
  ["/", ["index.html", "text/html"]],
  ["/brand/banner.svg", ["brand/banner.svg", "image/svg+xml"]],
  ["/brand/mark.svg", ["brand/mark.svg", "image/svg+xml"]],
  ["/brand/schedule.svg", ["brand/schedule.svg", "image/svg+xml"]],
  ["/brand/social.png", ["brand/social.png", "image/png"]],
  ["/manifest.webmanifest", ["manifest.webmanifest", "application/manifest+json"]],
  ["/bootstrap.js", ["bootstrap.js", "text/javascript"]],
  ["/workbench.css", ["workbench.css", "text/css"]],
  ["/wasm/sov_time_web.js", ["wasm/sov_time_web.js", "text/javascript"]],
  ["/wasm/sov_time_web_bg.wasm", ["wasm/sov_time_web_bg.wasm", "application/wasm"]],
]);
// Serve known static resources and the site shell. Use NGINX for delivery.
export function createStaticServer(directory) {
  const dist = resolve(directory);
  return createServer(async (request, response) => {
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
}

if (import.meta.main) {
  const port = Number(process.argv[3] ?? 3000);
  if (!Number.isInteger(port) || port < 0 || port > 65535) {
    throw new Error("Provide a port between 0 and 65535");
  }
  const server = createStaticServer(process.argv[2] ?? ".local/web-dist");
  server.listen(port, "127.0.0.1", () => {
    console.log(`SOV-TIME available at http://127.0.0.1:${server.address().port}/`);
  });
}
