// Observes declared input roots. It does not prove that the declaration is complete,
// establish a filesystem/network sandbox, or grant standards observer eligibility.
import { constants } from "node:fs";
import { access, lstat, readFile, realpath, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { identity, stable, checkEnvironment } from "./web-dist.mjs";

async function findTool(name, pathValue) {
  for (const directory of pathValue.split(":")) {
    if (!isAbsolute(directory)) throw new Error("PATH entries must be absolute");
    const path = join(directory, name);
    try { await access(path, constants.X_OK); return {path: await realpath(path), sha256: await identity(path)}; }
    catch (error) { if (!["ENOENT", "EACCES"].includes(error.code)) throw error; }
  }
  throw new Error(`Missing executable: ${name}`);
}

try {
  if (process.argv.length !== 4) throw new Error("Usage: capture-build-inputs.mjs approved-input-declaration.json output.json");
  checkEnvironment(process.env);
  const declaration = JSON.parse(await readFile(process.argv[2], "utf8"));
  if (!declaration.environment_id || !Array.isArray(declaration.roots) ||
      !declaration.roots.length || !declaration.provisioning_receipt_sha256?.match(/^[a-f0-9]{64}$/))
    throw new Error("A complete reviewed declaration and provisioning-receipt digest are required");
  const root = await realpath(process.cwd());
  const cargoHome = resolve(process.env.CARGO_HOME || join(process.env.HOME, ".cargo"));
  const rustupHome = resolve(process.env.RUSTUP_HOME || join(process.env.HOME, ".rustup"));
  const paths = new Set(); let directory = root;
  async function addIfExists(path) {
    try { await lstat(path); paths.add(path); }
    catch (error) { if (error.code !== "ENOENT") throw error; }
  }
  for (;;) {
    for (const name of ["config", "config.toml"]) await addIfExists(join(directory, ".cargo", name));
    const parent = dirname(directory); if (parent === directory) break; directory = parent;
  }
  for (const name of ["config", "config.toml"]) await addIfExists(join(cargoHome, name));
  const manifest = {schema_version: 1, state: "observed", environment_id: declaration.environment_id,
    provisioning_receipt_sha256: declaration.provisioning_receipt_sha256,
    cargo_home: cargoHome, rustup_home: rustupHome, path: process.env.PATH,
    roots: [], cargo_configs: [], tools: {}};
  for (const item of declaration.roots) {
    if (!isAbsolute(item.path) || !item.role) throw new Error("Every declared root needs a role and absolute path");
    manifest.roots.push({role: item.role, path: item.path, sha256: await identity(item.path)});
  }
  manifest.roots.sort((a,b) => a.role < b.role ? -1 : a.role > b.role ? 1 : a.path.localeCompare(b.path));
  for (const path of [...paths].sort()) manifest.cargo_configs.push({path, sha256: await identity(path)});
  for (const name of ["bash", "cargo", "rustc", "wasm-bindgen", "node"])
    manifest.tools[name] = await findTool(name, process.env.PATH);
  await writeFile(process.argv[3], `${stable(manifest)}\n`, {flag: "wx"});
} catch (error) { console.error(error.message); process.exitCode = 1; }
