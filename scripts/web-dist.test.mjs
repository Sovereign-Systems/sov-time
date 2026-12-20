import assert from "node:assert/strict";
import { test } from "node:test";
import { chmod, mkdtemp, mkdir, readFile, readdir, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { build, check, checkEnvironment, exportContext, identity, inputs, inventory, retireLegacy, sha256, stable } from "./web-dist.mjs";
import { createStaticServer } from "./serve-web.mjs";
const wasm = Buffer.from([0,97,115,109,1,0,0,0]);
async function fixture(t) {
  const root = await mkdtemp(join(tmpdir(), "sov-dist-unit-"));
  t.after(() => rm(root, {recursive: true, force: true}));
  await mkdir(join(root, "apps/web/static"), {recursive: true}); await mkdir(join(root, "ops"));
  for (const [path,text] of [["apps/web/static/index.html","<main>fixture</main>"],["Dockerfile","FROM scratch\n"],[".dockerignore","\n"],["ops/nginx.conf","# fixture\n"]]) await writeFile(join(root,path),text);
  let version="one", calls=0;
  const readInputs=async()=>{const record={fixture:version};return {key:sha256(stable(record)),record};};
  const builder=async output=>{calls++;await writeFile(join(output,"wasm/sov_time_web.js"),`// generated ${version}\n`);await writeFile(join(output,"wasm/sov_time_web_bg.wasm"),wasm);};
  return {root,readInputs,builder,change:value=>{version=value;},calls:()=>calls};
}
test("exact inputs and outputs reuse the generation",async t=>{
  const f=await fixture(t),a=await build(f.root,f),b=await build(f.root,f);
  assert.equal(a.reused,false);assert.equal(b.reused,true);assert.equal(f.calls(),1);assert.equal(a.output,b.output);
});
test("Cargo profile and compiler overrides are rejected before reuse",()=>{
  for(const key of ["CARGO_PROFILE_RELEASE_OPT_LEVEL","CARGO_PROFILE_RELEASE_LTO","CARGO_TARGET_DIR","RUSTFLAGS","RUSTC_WRAPPER","CC","LD_PRELOAD","NODE_OPTIONS","NODE_PATH","BASH_ENV","PYTHONPATH"]) assert.throws(()=>checkEnvironment({[key]:"changed"}),/Unadmitted build overrides/);
  assert.doesNotThrow(()=>checkEnvironment({PATH:"/usr/bin",HOME:"/tmp",CARGO_HOME:"/tmp/cargo",RUSTUP_HOME:"/tmp/rustup"}));
});
test("new inputs promote a generation while preserving previous bytes",async t=>{
  const f=await fixture(t),a=await build(f.root,f);f.change("two");const b=await build(f.root,f);
  assert.notEqual(a.output,b.output);assert.match(await readFile(join(a.output,"wasm/sov_time_web.js"),"utf8"),/one/);assert.match(await readFile(join(b.output,"wasm/sov_time_web.js"),"utf8"),/two/);
});
test("stale extra output cannot carry forward",async t=>{
  const f=await fixture(t),a=await build(f.root,f);await writeFile(join(a.output,"obsolete.js"),"stale");
  assert.equal(await check(f.root,await f.readInputs()),null);const b=await build(f.root,f);assert.notEqual(a.output,b.output);assert.equal((await inventory(b.output)).some(x=>x.path==="obsolete.js"),false);
});
test("corrupted WASM is rebuilt into a fresh generation",async t=>{
  const f=await fixture(t),a=await build(f.root,f);await writeFile(join(a.output,"wasm/sov_time_web_bg.wasm"),"broken");
  const b=await build(f.root,f);assert.notEqual(a.output,b.output);assert.deepEqual(await readFile(join(b.output,"wasm/sov_time_web_bg.wasm")),wasm);
});
test("failed builder preserves live generation and cleans temporary work",async t=>{
  const f=await fixture(t),a=await build(f.root,f);f.change("two");
  await assert.rejects(build(f.root,{...f,builder:async()=>{throw new Error("fixture failure");}}),/fixture failure/);
  assert.equal(await realpath(join(f.root,".local/web-dist")),a.output);assert.equal((await readdir(join(f.root,".local"))).includes("build-work"),false);
});
test("input drift during assembly prevents promotion",async t=>{
  const f=await fixture(t),a=await build(f.root,f);f.change("two");
  await assert.rejects(build(f.root,{...f,builder:async(...args)=>{await f.builder(...args);f.change("three");}}),/inputs changed/);assert.equal(await realpath(join(f.root,".local/web-dist")),a.output);
});
test("missing generated member, unknown output and output symlink fail closed",async t=>{
  const f=await fixture(t),a=await build(f.root,f);f.change("two");
  await assert.rejects(build(f.root,{...f,builder:async output=>{await writeFile(join(output,"wasm/sov_time_web_bg.wasm"),wasm);}}),/Missing distribution file/);
  await assert.rejects(build(f.root,{...f,builder:async(...args)=>{await f.builder(...args);await writeFile(join(args[0],"leftover.txt"),"unexpected");}}),/Unexpected distribution path/);
  await assert.rejects(build(f.root,{...f,builder:async(...args)=>{await f.builder(...args);await symlink("/etc/passwd",join(args[0],"extra-link"));}}),/symlink or special file/);
  assert.equal(await realpath(join(f.root,".local/web-dist")),a.output);
});
test("concurrent builds cannot share output",async t=>{
  const f=await fixture(t);let entered,release;const ready=new Promise(ok=>{entered=ok;}),gate=new Promise(ok=>{release=ok;});
  const first=build(f.root,{...f,builder:async(...args)=>{entered();await gate;await f.builder(...args);}});await ready;await assert.rejects(build(f.root,f),/Build lock exists/);release();await first;
});
test("legacy retirement is explicit and lossless",async t=>{
  const f=await fixture(t);await mkdir(join(f.root,".local/web-dist"),{recursive:true});await writeFile(join(f.root,".local/web-dist/old.txt"),"keep");
  await assert.rejects(build(f.root,f),/Legacy physical/);await assert.rejects(retireLegacy(f.root),/previews-stopped/);const backup=await retireLegacy(f.root,"--previews-stopped");assert.equal(await readFile(join(backup,"old.txt"),"utf8"),"keep");await build(f.root,f);
});
test("export is physical, complete, and refuses overwrite",async t=>{
  const f=await fixture(t),a=await build(f.root,f),context=await exportContext(f.root,await f.readInputs());
  assert.equal(stable(await inventory(join(context,".local/web-dist"))),stable(a.receipt.files));assert.equal(await realpath(join(context,".local/web-dist")),join(context,".local/web-dist"));assert.ok(JSON.parse(await readFile(join(context,"export-manifest.json"),"utf8")).files.some(x=>x.path==="Dockerfile"));await assert.rejects(exportContext(f.root,await f.readInputs()),/already exists/);
});
test("running preview stays on its generation after promotion",async t=>{
  const f=await fixture(t);await build(f.root,f);const server=createStaticServer(join(f.root,".local/web-dist"));await new Promise(ok=>server.listen(0,"127.0.0.1",ok));t.after(()=>new Promise(ok=>server.close(ok)));
  const url=`http://127.0.0.1:${server.address().port}/wasm/sov_time_web.js`;f.change("two");await build(f.root,f);assert.match(await(await fetch(url)).text(),/one/);assert.match(await readFile(join(f.root,".local/web-dist/wasm/sov_time_web.js"),"utf8"),/two/);
});
test("input identity follows symlink target changes and rejects cycles",async t=>{
  const f=await fixture(t),target=join(f.root,"input.txt"),link=join(f.root,"link");await writeFile(target,"a");await symlink(target,link);const before=await identity(link);await writeFile(target,"b");assert.notEqual(await identity(link),before);
  const cycle=join(f.root,"cycle");await mkdir(cycle);await symlink(cycle,join(cycle,"back"));await assert.rejects(identity(cycle),/Input cycle/);
});
test("material input collector binds source, configuration, external roots and executable identities", async t => {
  const f = await fixture(t);
  for (const path of [".cargo", ".local", "scripts", "crates/domain/src", "bin", "home/.cargo", "home/.rustup"])
    await mkdir(join(f.root,path), {recursive:true});
  const sourceFiles = {"Cargo.toml":"[workspace]\n", "Cargo.lock":'[[package]]\nname = "wasm-bindgen"\nversion = "0.2.130"\n',
    "rust-toolchain.toml":'[toolchain]\nchannel = "1.99.1"\n', ".cargo/config.toml":"# fixture config\n",
    "scripts/build-web.sh":"# fixture\n", "scripts/web-dist.mjs":"// fixture\n", "scripts/serve-web.mjs":"// fixture\n",
    "crates/domain/src/lib.rs":"// fixture source one\n", "sdk.txt":"synthetic SDK input\n"};
  for (const [path,value] of Object.entries(sourceFiles)) await writeFile(join(f.root,path),value);
  const versions = {bash:"synthetic bash",cargo:"cargo 1.99.1 (fixture)",rustc:"rustc 1.99.1 (fixture)","wasm-bindgen":"wasm-bindgen 0.2.130",node:"v24.0.0"};
  const env={PATH:join(f.root,"bin"),HOME:join(f.root,"home")};
  const manifest={schema_version:1,state:"observed",environment_id:"synthetic-controller-test-only",
    provisioning_receipt_sha256:sha256("synthetic provision; not a qualified SDK"),cargo_home:join(env.HOME,".cargo"),
    rustup_home:join(env.HOME,".rustup"),path:env.PATH,roots:[],cargo_configs:[],tools:{}};
  for (const [name,version] of Object.entries(versions)) {
    const path=join(env.PATH,name);await writeFile(path,`#!/bin/sh\nprintf '%s\\n' '${version}'\n`);await chmod(path,0o755);
    manifest.tools[name]={path:await realpath(path),sha256:await identity(path)};
  }
  for (const role of ["rust-toolchain-and-sysroots","locked-package-sources","native-sdk-and-host-runtime","wasm-bindgen-generator"])
    manifest.roots.push({role,path:join(f.root,"sdk.txt"),sha256:await identity(join(f.root,"sdk.txt"))});
  // A project-confined fixture can inherit real ancestor Cargo configuration.
  // Bind each actual layer without changing the collector or its drift checks.
  const configCandidates = new Set();
  for (let directory = f.root;; directory = dirname(directory)) {
    for (const name of ["config", "config.toml"]) configCandidates.add(join(directory, ".cargo", name));
    if (dirname(directory) === directory) break;
  }
  for (const name of ["config", "config.toml"]) configCandidates.add(join(manifest.cargo_home, name));
  for (const path of [...configCandidates].sort()) {
    try { await readFile(path); }
    catch (error) { if (error.code === "ENOENT") continue; throw error; }
    manifest.cargo_configs.push({path, sha256: await identity(path)});
  }
  await writeFile(join(f.root,".local/build-inputs.json"),stable(manifest));
  const before=await inputs(f.root,env);assert.equal((await inputs(f.root,env)).key,before.key);
  assert.equal(before.record.environment.CARGO_TARGET_DIR,join(f.root,".local/build-work/cargo"));
  assert.equal(before.record.environment.TMPDIR,join(f.root,".local/build-work/tmp"));
  assert.equal(before.record.assembly_output,join(f.root,".local/build-work/stage/web"));
  await writeFile(join(f.root,"crates/domain/src/lib.rs"),"// fixture source two\n");assert.notEqual((await inputs(f.root,env)).key,before.key);
  await assert.rejects(inputs(f.root,{...env,CARGO_PROFILE_RELEASE_OPT_LEVEL:"2"}),/Unadmitted build overrides/);
  await writeFile(join(f.root,".cargo/config.toml"),"# changed\n");await assert.rejects(inputs(f.root,env),/configuration layer drift/);
  await writeFile(join(f.root,".cargo/config.toml"),sourceFiles[".cargo/config.toml"]);
  await writeFile(join(f.root,"sdk.txt"),"changed SDK\n");await assert.rejects(inputs(f.root,env),/External input drift/);
  await writeFile(join(f.root,"sdk.txt"),sourceFiles["sdk.txt"]);
  await writeFile(join(env.PATH,"cargo"),"#!/bin/sh\nexit 1\n");await assert.rejects(inputs(f.root,env),/Executable identity drift/);
});
test("embedded input tampering and malformed receipt envelopes cannot be reused or exported", async t => {
  const f=await fixture(t),live=await build(f.root,f),path=join(dirname(live.output),"receipt.json");
  const original=JSON.parse(await readFile(path,"utf8"));
  for (const altered of [{...original,inputs:{fixture:"forged"}},
      {schema_version:1,input_key:original.input_key,files:original.files}, {...original,files:null}]) {
    await writeFile(path,stable(altered));
    await assert.rejects(check(f.root,await f.readInputs()),/Malformed/);
    await assert.rejects(exportContext(f.root,await f.readInputs()),/Malformed/);
  }
  await writeFile(path,stable(original));assert.ok(await check(f.root,await f.readInputs()));
});
test("preexisting build work is rejected without deleting its contents", async t => {
  const f=await fixture(t),work=join(f.root,".local/build-work");await mkdir(work,{recursive:true});
  await writeFile(join(work,"preserve.txt"),"prior interrupted work");
  await assert.rejects(build(f.root,f),/EEXIST/);
  assert.equal(await readFile(join(work,"preserve.txt"),"utf8"),"prior interrupted work");
});
