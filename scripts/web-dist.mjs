// Assemble and validate a separate generation before changing the live pointer.
import { createHash, randomUUID } from "node:crypto";
import { constants } from "node:fs";
import { access, cp, lstat, mkdir, mkdtemp, readFile, readdir, realpath, rename,
  rm, symlink, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { spawn } from "node:child_process";

const requiredRoles = ["rust-toolchain-and-sysroots", "locked-package-sources",
  "native-sdk-and-host-runtime", "wasm-bindgen-generator"];
const tools = ["bash", "cargo", "rustc", "wasm-bindgen", "node"];
const rootFiles = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml",
  "scripts/build-web.sh", "scripts/web-dist.mjs", "scripts/serve-web.mjs"];
const digestPattern = /^[a-f0-9]{64}$/;
export const stable = value => value === null || typeof value !== "object"
  ? JSON.stringify(value) : Array.isArray(value) ? `[${value.map(stable).join(",")}]`
    : `{${Object.keys(value).sort().map(k => `${JSON.stringify(k)}:${stable(value[k])}`).join(",")}}`;
export const sha256 = data => createHash("sha256").update(data).digest("hex");
const exists = async path => { try { await lstat(path); return true; }
  catch (error) { if (error.code === "ENOENT") return false; throw error; } };
const inside = (base, path) => { const rel = relative(base, path);
  return rel !== "" && !rel.startsWith(`..${sep}`) && rel !== ".." && !isAbsolute(rel); };

// Follow declared input symlinks and bind both their target and target contents.
// Reject cycles and special files. Do not use this for distribution outputs.
export async function identity(path, ancestry = new Set()) {
  const physical = await realpath(path);
  if (ancestry.has(physical)) throw new Error(`Input cycle: ${path}`);
  const next = new Set(ancestry); next.add(physical);
  const stat = await lstat(path);
  if (stat.isSymbolicLink()) return sha256(stable({target: physical,
    content: await identity(physical, ancestry)}));
  if (stat.isFile()) return sha256(await readFile(path));
  if (!stat.isDirectory()) throw new Error(`Unsupported input kind: ${path}`);
  const entries = [];
  for (const name of (await readdir(path)).sort())
    entries.push([name, await identity(join(path, name), next)]);
  return sha256(stable(entries));
}

export async function inventory(directory) {
  const files = [];
  async function visit(path, prefix) {
    for (const entry of (await readdir(path, {withFileTypes: true})).sort((a,b) => a.name.localeCompare(b.name, "en"))) {
      const name = prefix ? `${prefix}/${entry.name}` : entry.name;
      const full = join(path, entry.name);
      if (entry.isDirectory()) await visit(full, name);
      else if (entry.isFile()) { const bytes = await readFile(full);
        files.push({path: name, size: bytes.length, sha256: sha256(bytes)}); }
      else throw new Error(`Distribution/source symlink or special file rejected: ${name}`);
    }
  }
  await visit(directory, "");
  return files.sort((a,b) => a.path < b.path ? -1 : a.path > b.path ? 1 : 0);
}

export function checkEnvironment(env) {
  const allowed = new Set(["CARGO_HOME", "RUSTUP_HOME"]);
  const rejected = Object.keys(env).filter(key =>
    (/^(?:CARGO_|RUST|NODE_|UV_THREADPOOL_SIZE$|OPENSSL_CONF$|SSL_CERT|BASH_ENV$|ENV$|PYTHON|CC$|CXX$|AR$|CFLAGS$|CXXFLAGS$|CPPFLAGS$|LDFLAGS$|LD_PRELOAD$|LD_LIBRARY_PATH$|PKG_CONFIG|WASM_BINDGEN)/.test(key))
    && !allowed.has(key));
  if (rejected.length) throw new Error(`Unadmitted build overrides: ${rejected.sort().join(", ")}. Unset them or revise the qualified build tuple.`);
}

async function cargoConfigs(root, cargoHome) {
  const paths = new Set(); let directory = root;
  for (;;) {
    for (const name of ["config", "config.toml"]) {
      const path = join(directory, ".cargo", name);
      if (await exists(path)) paths.add(path);
    }
    const parent = dirname(directory); if (parent === directory) break; directory = parent;
  }
  for (const name of ["config", "config.toml"]) {
    const path = join(cargoHome, name); if (await exists(path)) paths.add(path);
  }
  return Promise.all([...paths].sort().map(async path => ({path, sha256: await identity(path)})));
}

async function executable(name, pathValue) {
  const directories = pathValue.split(":");
  if (directories.some(directory => !isAbsolute(directory))) throw new Error("PATH must contain only absolute directories");
  for (const directory of directories) {
    const path = join(directory, name);
    try { await access(path, constants.X_OK); return {path: await realpath(path), sha256: await identity(path)}; }
    catch (error) { if (!["ENOENT", "EACCES"].includes(error.code)) throw error; }
  }
  throw new Error(`Missing executable: ${name}`);
}

async function commandText(command, args, options) {
  return new Promise((ok, fail) => {
    const child = spawn(command, args, {...options, stdio: ["ignore", "pipe", "pipe"]});
    const deadline = setTimeout(() => child.kill("SIGKILL"), 30000);
    let output = "", diagnostics = "";
    child.stdout.on("data", bytes => { output += bytes; if (output.length > 65536) child.kill(); });
    child.stderr.on("data", bytes => { diagnostics += bytes; if (diagnostics.length > 65536) child.kill(); });
    child.once("error", error => { clearTimeout(deadline); fail(error); });
    child.once("exit", code => { clearTimeout(deadline); code === 0 ? ok(output.trim()) : fail(new Error(`Tool identity command failed: ${command}`)); });
  });
}

async function observedManifest(root, env, cargoHome, rustupHome, configs, toolIds) {
  const manifestPath = join(root, ".local/build-inputs.json");
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  if (manifest.schema_version !== 1 || manifest.state !== "observed" ||
      typeof manifest.environment_id !== "string" || !manifest.environment_id ||
      !digestPattern.test(manifest.provisioning_receipt_sha256 || "") ||
      !Array.isArray(manifest.roots) || !Array.isArray(manifest.cargo_configs))
    throw new Error("Missing or malformed observed build-input manifest; see the controlled build design");
  for (const role of requiredRoles)
    if (!manifest.roots.some(item => item.role === role)) throw new Error(`Unbound external input role: ${role}`);
  for (const item of manifest.roots) {
    if (!isAbsolute(item.path) || !digestPattern.test(item.sha256 || "")) throw new Error("Malformed input root");
    if (await identity(item.path) !== item.sha256) throw new Error(`External input drift: ${item.role}`);
  }
  if (stable(configs) !== stable(manifest.cargo_configs)) throw new Error("Cargo configuration layer drift");
  if (stable(toolIds) !== stable(manifest.tools)) throw new Error("Executable identity drift");
  if (manifest.cargo_home !== cargoHome || manifest.rustup_home !== rustupHome ||
      manifest.path !== env.PATH) throw new Error("Provisioned build environment drift");
  return sha256(stable(manifest));
}

export async function inputs(root, env = process.env, mode = "controlled") {
  if (mode === "controlled") checkEnvironment(env);
  if (!env.HOME || !isAbsolute(env.HOME) || !env.PATH) throw new Error("Absolute HOME and PATH are required");
  const cargoHome = resolve(env.CARGO_HOME || join(env.HOME, ".cargo"));
  const rustupHome = resolve(env.RUSTUP_HOME || join(env.HOME, ".rustup"));
  const configs = await cargoConfigs(root, cargoHome);
  const toolIds = {};
  for (const name of tools) toolIds[name] = await executable(name, env.PATH);
  const manifestDigest = mode === "controlled"
    ? await observedManifest(root, env, cargoHome, rustupHome, configs, toolIds)
    : null;
  const source = [];
  for (const path of rootFiles) source.push({path, sha256: await identity(join(root, path))});
  for (const directory of ["apps", "crates"])
    for (const item of await inventory(join(root, directory))) source.push({...item, path: `${directory}/${item.path}`});
  const controlledEnv = {PATH: env.PATH, HOME: env.HOME, CARGO_HOME: cargoHome,
    RUSTUP_HOME: rustupHome, LANG: "C.UTF-8", LC_ALL: "C.UTF-8", TZ: "UTC"};
  const versions = {};
  for (const [name, args] of [["cargo", ["-vV"]], ["rustc", ["-vV"]], ["wasm-bindgen", ["--version"]], ["node", ["--version"]]])
    versions[name] = await commandText(name, args, {cwd: root, env: controlledEnv});
  const channel = (await readFile(join(root, "rust-toolchain.toml"), "utf8")).match(/^channel\s*=\s*"([0-9.]+)"$/m)?.[1];
  const lockedBindgen = [...(await readFile(join(root, "Cargo.lock"), "utf8")).matchAll(/^name = "wasm-bindgen"\r?\nversion = "([^"]+)"$/gm)].map(match => match[1]);
  if (!channel || !versions.rustc.startsWith(`rustc ${channel} `) || !versions.cargo.startsWith(`cargo ${channel} `)
      || lockedBindgen.length !== 1 || versions["wasm-bindgen"] !== `wasm-bindgen ${lockedBindgen[0]}`
      || !/^v24\./.test(versions.node)) throw new Error("Pinned compiler, Cargo, wasm-bindgen or Node identity mismatch");
  const record = {schema_version: 1, target: "wasm32-unknown-unknown", profile: "release", mode,
    package: "sov-time-web", cargo_mode: mode === "controlled" ? "--frozen" : "--locked",
    input_manifest_sha256: manifestDigest,
    working_directory: root, assembly_output: join(root, ".local/build-work/stage/web"),
    source: source.sort((a,b) => a.path < b.path ? -1 : a.path > b.path ? 1 : 0),
    configs, tools: toolIds, versions, environment: {...controlledEnv,
      CARGO_TARGET_DIR: join(root, ".local/build-work/cargo"), TMPDIR: join(root, ".local/build-work/tmp")}};
  return {key: sha256(stable(record)), record};
}

async function validateOutput(root, output) {
  const files = await inventory(output);
  const staticFiles = await inventory(join(root, "apps/web/static"));
  const expected = new Map(staticFiles.map(file => [file.path, file]));
  for (const file of staticFiles) {
    const actual = files.find(item => item.path === file.path);
    if (!actual || actual.sha256 !== file.sha256) throw new Error(`Static asset mismatch: ${file.path}`);
  }
  for (const file of files) {
    const generated = ["wasm/sov_time_web.js", "wasm/sov_time_web_bg.wasm"].includes(file.path)
      || /^wasm\/snippets\/(?:[\w-]+\/)+[\w-]+\.js$/.test(file.path);
    if (!expected.has(file.path) && !generated) throw new Error(`Unexpected distribution path: ${file.path}`);
    if (!file.size) throw new Error(`Empty distribution file: ${file.path}`);
  }
  for (const name of ["wasm/sov_time_web.js", "wasm/sov_time_web_bg.wasm"])
    if (!files.some(item => item.path === name)) throw new Error(`Missing distribution file: ${name}`);
  const wasm = await readFile(join(output, "wasm/sov_time_web_bg.wasm"));
  if (!wasm.subarray(0,8).equals(Buffer.from([0,97,115,109,1,0,0,0]))) throw new Error("Invalid WASM header");
  return files;
}

async function current(root) {
  const pointer = join(root, ".local/web-dist");
  if (!(await exists(pointer))) return null;
  if (!(await lstat(pointer)).isSymbolicLink()) throw new Error("Legacy physical web-dist requires the explicit retirement procedure");
  const output = await realpath(pointer);
  const generations = await realpath(join(root, ".local/web-generations"));
  if (!inside(generations, output) || !/^g-[a-f0-9-]+\/web$/.test(relative(generations, output).split(sep).join("/")))
    throw new Error("Distribution pointer leaves the managed generation namespace");
  const receipt = JSON.parse(await readFile(join(dirname(output), "receipt.json"), "utf8"));
  if (!receipt || typeof receipt !== "object" || Array.isArray(receipt)
      || stable(Object.keys(receipt).sort()) !== stable(["files", "input_key", "inputs", "schema_version"])
      || receipt.schema_version !== 1 || !digestPattern.test(receipt.input_key || "")
      || !receipt.inputs || typeof receipt.inputs !== "object" || Array.isArray(receipt.inputs)
      || sha256(stable(receipt.inputs)) !== receipt.input_key || !Array.isArray(receipt.files)
      || !receipt.files.length) throw new Error("Malformed or internally inconsistent build receipt; explicit recovery required");
  const paths = new Set();
  for (const file of receipt.files) {
    if (!file || stable(Object.keys(file).sort()) !== stable(["path", "sha256", "size"])
        || typeof file.path !== "string" || !file.path || file.path.startsWith("/")
        || file.path.split("/").some(part => !part || part === "." || part === "..")
        || !Number.isSafeInteger(file.size) || file.size <= 0 || !digestPattern.test(file.sha256 || "")
        || paths.has(file.path)) throw new Error("Malformed build receipt file inventory; explicit recovery required");
    paths.add(file.path);
  }
  return {output, receipt};
}

export async function check(root, input) {
  const live = await current(root);
  if (!live || live.receipt.input_key !== input.key) return null;
  if (stable(live.receipt.inputs) !== stable(input.record)) throw new Error("Receipt input record does not match the observed current inputs");
  try {
    const actual = await validateOutput(root, live.output);
    if (stable(actual) !== stable(live.receipt.files)) return null;
    return live;
  } catch (error) {
    if (error.code === "EACCES") throw error;
    return null; // A changed/missing/extra output requires a fresh generation.
  }
}

async function lock(root, operation) {
  await mkdir(join(root, ".local"), {recursive: true});
  const path = join(root, ".local/web-build.lock");
  try { await mkdir(path); } catch (error) {
    if (error.code === "EEXIST") throw new Error("Build lock exists. Another build or an interrupted build needs explicit recovery.");
    throw error;
  }
  try {
    await writeFile(join(path, "owner.json"), `${stable({pid: process.pid, started_at: new Date().toISOString()})}\n`, {flag: "wx"});
    return await operation();
  } finally { await rm(path, {recursive: true, force: true}); }
}

async function run(command, args, options) {
  await new Promise((ok, fail) => {
    const child = spawn(command, args, {...options, stdio: "inherit"});
    child.once("error", fail);
    child.once("exit", (code, signal) => code === 0 ? ok() : fail(new Error(`Builder failed: ${code ?? signal}`)));
  });
}

// Injected readers/builders are for isolated controller unit tests; CLI uses only production defaults.
export async function build(root, {readInputs = () => inputs(root), builder} = {}) {
  return lock(root, async () => {
    const before = await readInputs();
    const reused = await check(root, before); if (reused) return {...reused, reused: true};
    const generations = join(root, ".local/web-generations"); await mkdir(generations, {recursive: true});
    // Stable output-only locations are bound in the input record. Refuse any
    // preexisting work directory; never delete somebody else's interrupted work.
    const work = join(root, ".local/build-work"); await mkdir(work);
    const stage = join(work, "stage"), output = join(stage, "web");
    let promoted = false;
    try {
      await mkdir(join(output, "wasm"), {recursive: true}); await mkdir(join(work, "tmp"));
      console.error("Building the release WASM distribution in a fresh generation");
      if (builder) await builder(output, work);
      else await run("bash", ["scripts/build-web.sh", output, before.record.cargo_mode], {cwd: root, env: before.record.environment});
      for (const file of await inventory(join(root, "apps/web/static"))) {
        await mkdir(dirname(join(output, file.path)), {recursive: true});
        await cp(join(root, "apps/web/static", file.path), join(output, file.path), {force: false, errorOnExist: true});
      }
      const files = await validateOutput(root, output);
      const after = await readInputs();
      if (before.key !== after.key) throw new Error("Build inputs changed during assembly");
      const receipt = {schema_version: 1, input_key: before.key, inputs: before.record, files};
      await writeFile(join(stage, "receipt.json"), `${stable(receipt)}\n`, {flag: "wx"});
      const generation = join(generations, `g-${randomUUID()}`);
      await rename(stage, generation);
      const pointerTemp = join(root, `.local/.web-dist-${randomUUID()}`);
      try {
        await symlink(relative(join(root, ".local"), join(generation, "web")), pointerTemp);
        await rename(pointerTemp, join(root, ".local/web-dist"));
      } finally { await rm(pointerTemp, {force: true}); }
      promoted = true;
      return {output: join(generation, "web"), receipt, reused: false};
    } finally {
      if (!promoted) await rm(stage, {recursive: true, force: true});
      await rm(work, {recursive: true, force: true});
    }
  });
}

export async function exportContext(root, input) {
  return lock(root, async () => {
    const live = await check(root, input); if (!live) throw new Error("No verified current generation");
    const destination = join(root, ".local/release-export");
    if (await exists(destination)) throw new Error("release-export already exists; preserve or remove it explicitly");
    const stage = await mkdtemp(join(root, ".local/.release-export-"));
    try {
      await mkdir(join(stage, ".local")); await mkdir(join(stage, "deploy"));
      await cp(live.output, join(stage, ".local/web-dist"), {recursive: true, dereference: false});
      if (stable(await inventory(join(stage, ".local/web-dist"))) !== stable(live.receipt.files))
        throw new Error("Export copy integrity mismatch");
      for (const file of ["Dockerfile", ".dockerignore", "deploy/nginx.conf"])
        await cp(join(root, file), join(stage, file), {errorOnExist: true});
      await writeFile(join(stage, "build-receipt.json"), `${stable(live.receipt)}\n`, {flag: "wx"});
      const files = await inventory(stage);
      await writeFile(join(stage, "export-manifest.json"), `${stable({schema_version: 1, files})}\n`, {flag: "wx"});
      await rename(stage, destination); return destination;
    } catch (error) { await rm(stage, {recursive: true, force: true}); throw error; }
  });
}

export async function retireLegacy(root, confirmation) {
  if (confirmation !== "--previews-stopped") throw new Error("Retirement requires --previews-stopped after stopping all previews");
  return lock(root, async () => {
    const path = join(root, ".local/web-dist"); const info = await lstat(path);
    if (!info.isDirectory() || info.isSymbolicLink()) throw new Error("Only a legacy physical directory may be retired");
    const destination = join(root, `.local/legacy-web-dist-${randomUUID()}`);
    await rename(path, destination); return destination;
  });
}

if (import.meta.main) {
  try {
    const root = await realpath(process.cwd()); const command = process.argv[2];
    const option = process.argv[3];
    if (command === "retire-legacy") console.log(await retireLegacy(root, option));
    else {
      if (process.argv.length > 4 || (option && option !== "--development"))
        throw new Error("Use --development for local builds, or provide a controlled input manifest");
      const readInputs = () => inputs(root, process.env, option ? "development" : "controlled");
      if (command === "build") console.log((await build(root, {readInputs})).output);
      else if (["source", "check", "export"].includes(command)) {
        const input = await readInputs();
        if (command === "source") console.log(input.key);
        else if (command === "check") { if (!(await check(root, input))) process.exitCode = 1; }
        else console.log(await exportContext(root, input));
      } else throw new Error("Usage: web-dist.mjs source|check|build|export [--development] or retire-legacy --previews-stopped");
    }
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
