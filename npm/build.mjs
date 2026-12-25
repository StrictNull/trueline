// node npm/build.mjs [--all]
// Puts the packages together in npm/dist and packs them. README.md says how to build the programs for other systems.
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, join } from "node:path";
import { notices } from "./notices.mjs";

const PLATFORMS = [
  { os: "darwin", cpu: "arm64", triple: "aarch64-apple-darwin", title: "macOS on Apple silicon" },
  { os: "darwin", cpu: "x64", triple: "x86_64-apple-darwin", title: "macOS on Intel" },
  // Static programs, so they run with glibc and with musl. That is why these packages have no "libc" field.
  { os: "linux", cpu: "arm64", triple: "aarch64-unknown-linux-musl", title: "Linux on arm64" },
  { os: "linux", cpu: "x64", triple: "x86_64-unknown-linux-musl", title: "Linux on x64" },
  { os: "win32", cpu: "x64", triple: "x86_64-pc-windows-gnu", title: "Windows on x64" },
];
// Under the name of the organisation, so nobody else can publish one. The package that people install is only called trueline.
const nameOf = (p) => `@strictnull/trueline-${p.os}-${p.cpu}`;
const programOf = (p) => `trueline${p.os === "win32" ? ".exe" : ""}`;
const builtOf = (p) => join(root, "target", p.triple, "release", programOf(p));

const root = join(import.meta.dirname, "..");
const dist = join(import.meta.dirname, "dist");
const read = (path) => JSON.parse(readFileSync(join(root, path), "utf8"));
const write = (path, value) => writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
const run = (command, args, options) => execFileSync(command, args, { cwd: root, stdio: "inherit", ...options });

function stop(message) {
  console.error(message);
  process.exit(1);
}

const workspace = readFileSync(join(root, "Cargo.toml"), "utf8").split("[workspace.package]")[1];
// A program can have the paths of its source files in it, and those start with the name of whoever builds it.
const flags = [process.env.RUSTFLAGS ?? "", `--remap-path-prefix=${process.env.CARGO_HOME ?? join(homedir(), ".cargo")}=/cargo`, `--remap-path-prefix=${root}=/trueline`];
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.flatMap((f, i) => (i ? [f] : f.split(" "))).filter(Boolean).join("\x1f") };
const isPersonal = (path) => readFileSync(path).includes(homedir());

const [version, license] = ["version", "license"].map((key) => workspace.match(new RegExp(`^${key} = "(.+)"`, "m"))[1]);

const args = process.argv.slice(2);
const all = args.includes("--all");
const unknown = args.find((a) => a !== "--all");
if (unknown) stop(`Unknown option ${unknown}. Use node npm/build.mjs, or node npm/build.mjs --all.`);

const chosen = all ? PLATFORMS : PLATFORMS.filter((p) => p.os === process.platform && p.cpu === process.arch);
if (!chosen.length) stop(`There is no package for ${process.platform}-${process.arch}.`);
if (all) {
  const missing = PLATFORMS.filter((p) => !existsSync(builtOf(p)));
  if (missing.length) stop(`Build these first. npm/README.md says how.\n${missing.map((p) => `  target/${p.triple}/release/${programOf(p)}`).join("\n")}`);
} else {
  run("cargo", ["build", "--release", "-p", "trueline", "--target", chosen[0].triple], { env });
}
if (!existsSync(join(import.meta.dirname, "node_modules"))) stop("Run `bun install` or `npm install` in npm/ first. The engine needs TypeScript.");

// Before anything is thrown away: it stops when a licence text is missing.
const others = notices();
rmSync(dist, { recursive: true, force: true });
const main = read("npm/trueline/package.json");

function finish(folder, manifest) {
  // npm always packs LICENSE, and the notices only when they are listed.
  write(join(folder, "package.json"), { name: manifest.name, version, license, repository: main.repository, ...manifest, files: [...manifest.files, "THIRD-PARTY-NOTICES.txt"] });
  copyFileSync(join(root, "LICENSE"), join(folder, "LICENSE"));
  writeFileSync(join(folder, "THIRD-PARTY-NOTICES.txt"), others);
}

const personal = chosen.filter((p) => isPersonal(builtOf(p)));
if (personal.length) stop(`These have the path of your home folder in them. Build them with the flags in npm/README.md.\n${personal.map((p) => `  ${builtOf(p)}`).join("\n")}`);
for (const p of chosen) {
  const folder = join(dist, nameOf(p));
  const program = join(folder, "bin", programOf(p));
  mkdirSync(join(folder, "bin"), { recursive: true });
  copyFileSync(builtOf(p), program);
  // Artifacts from CI come back without it.
  chmodSync(program, 0o755);
  writeFileSync(join(folder, "README.md"), `The Trueline program for ${p.title}. Install [trueline](https://www.npmjs.com/package/trueline) instead of this package.\n`);
  finish(folder, { name: nameOf(p), description: `The Trueline program for ${p.title}`, files: ["bin"], os: [p.os], cpu: [p.cpu] });
}

const folder = join(dist, "trueline");
cpSync(join(root, "npm/trueline"), folder, { recursive: true });
const page = join(folder, "README.md");
writeFileSync(page, readFileSync(page, "utf8").replace("{{license}}", license));
for (const part of ["index.mjs", "lib", "README.md"]) {
  const from = join(root, "render", part);
  if (existsSync(from)) cpSync(from, join(folder, "render", part), { recursive: true });
}
const engine = join(folder, "engine");
run("crates/wasm/build.sh", [engine]);
const tsc = "--declaration --target es2022 --module esnext --moduleResolution bundler --lib es2022,dom --types node --strict".split(" ");
run(join(import.meta.dirname, "node_modules/.bin/tsc"), [join(engine, "engine.ts"), ...tsc, "--ignoreConfig"], { cwd: import.meta.dirname });
rmSync(join(engine, "engine.ts"));
for (const part of ["engine", "exporter", "checker"]) {
  if (isPersonal(join(engine, `${part}.wasm`))) stop(`${part}.wasm has the path of your home folder in it.`);
}

// What `check --render` uses. Any version, so that an extra nobody asked for never stops an install.
const extras = Object.keys(read("render/package.json").dependencies);
finish(folder, {
  ...main,
  optionalDependencies: Object.fromEntries(PLATFORMS.map((p) => [nameOf(p), version])),
  peerDependencies: Object.fromEntries(extras.map((name) => [name, "*"])),
  peerDependenciesMeta: Object.fromEntries(extras.map((name) => [name, { optional: true }])),
});

const kb = (bytes) => `${Math.round(bytes / 1000)} kB`.padStart(8);
for (const p of [...chosen.map(nameOf), "trueline"]) {
  const [packed] = JSON.parse(run("npm", ["pack", "--json", "--pack-destination", dist], { cwd: join(dist, p), stdio: ["ignore", "pipe", "inherit"] }));
  console.log(`\nnpm/dist/${basename(packed.filename)}: ${kb(packed.size).trim()} to download`);
  const parts = {};
  for (const f of packed.files) {
    const part = f.path.includes("/") ? `${f.path.split("/")[0]}/` : f.path;
    parts[part] = (parts[part] ?? 0) + f.size;
  }
  for (const [part, size] of Object.entries(parts)) console.log(`${kb(size)}  ${part}`);
}
