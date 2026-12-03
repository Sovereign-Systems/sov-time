import { createHash } from "node:crypto";
import { readFile, readdir, rename, writeFile } from "node:fs/promises";
import { join } from "node:path";

const dist = ".local/web-dist";
const receipt = ".local/web-dist.sha256";
const buildFiles = [
  ".cargo/config.toml", "Cargo.lock", "Cargo.toml", "rust-toolchain.toml",
  "scripts/build-web.sh", "scripts/web-dist.mjs",
];
const webArtifacts = ["wasm/sov_time_web.js", "wasm/sov_time_web_bg.wasm"];

async function files(directory) {
  const entries = await readdir(directory, { withFileTypes: true, recursive: true });
  return entries.filter(entry => entry.isFile()).map(entry => join(entry.parentPath, entry.name));
}

async function fingerprint(paths) {
  const hash = createHash("sha256");
  for (const path of paths.sort()) {
    const content = createHash("sha256").update(await readFile(path)).digest("hex");
    hash.update(JSON.stringify([path, content]));
  }
  return hash.digest("hex");
}

async function sourceFingerprint() {
  const environment = Object.entries(process.env)
    .filter(([name]) => /^(?:RUST|CARGO_(?:BUILD_|ENCODED_|TARGET_WASM32_))/.test(name)
      && name !== "RUSTUP_HOME")
    .sort(([left], [right]) => left.localeCompare(right));
  const hash = await fingerprint([...buildFiles, ...await files("apps"), ...await files("crates")]);
  return createHash("sha256").update(JSON.stringify([hash, environment])).digest("hex");
}

async function distributionFingerprint() {
  const staticFiles = await files("apps/web/static");
  const required = staticFiles.map(path => join(dist, path.slice("apps/web/static/".length)));
  for (const path of [...required, ...webArtifacts.map(path => join(dist, path))]) {
    if ((await readFile(path)).length === 0) throw new Error(`Empty artifact: ${path}`);
  }
  const wasm = await readFile(join(dist, webArtifacts[1]));
  if (wasm.length < 8 || wasm.readBigUInt64LE(0) !== 0x000000016d736100n) {
    throw new Error("Invalid WebAssembly header");
  }
  return fingerprint(await files(dist));
}

try {
  const [operation, expectedSource] = process.argv.slice(2);
  const source = await sourceFingerprint();
  if (operation === "source") {
    console.log(source);
  } else if (operation === "check") {
    const recorded = await readFile(receipt, "utf8");
    if (recorded !== `${source} ${await distributionFingerprint()}\n`) process.exitCode = 1;
  } else if (operation === "seal") {
    if (source !== expectedSource) throw new Error("Build inputs changed. Run startup again.");
    const temporary = `${receipt}.${process.pid}`;
    await writeFile(temporary, `${source} ${await distributionFingerprint()}\n`, { flag: "wx" });
    await rename(temporary, receipt);
  } else {
    throw new Error("Expected source, check or seal");
  }
} catch (error) {
  if (process.argv[2] !== "check") console.error(error.message);
  process.exitCode = 1;
}
