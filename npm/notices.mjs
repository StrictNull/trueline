// node npm/notices.mjs
// Collects the licence texts of everything from others that ends up inside a program. build.mjs puts the result in every package.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

const root = join(import.meta.dirname, "..");
const cargo = (...args) => execFileSync("cargo", [...args, "--locked"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] });
const own = (name) => readFileSync(join(import.meta.dirname, "notices", `${name}.txt`), "utf8");

// Code that is no Cargo package. When Rust or Tailwind's data gets a new version, look at these texts again.
const OTHERS = [
  ["The Rust standard library", "rust"],
  ["Tailwind CSS: its theme, colours and class names", "tailwind"],
  ["musl, in the programs for Linux", "musl"],
  ["MinGW-w64, in the program for Windows", "mingw-w64"],
];
// Packages that come without the text of their licence, by repository.
const MISSING = { "https://github.com/oxc-project/oxc": "oxc" };

// With a choice of licences, we take MIT.
function filesOf({ license }, names) {
  const texts = names.filter((n) => /^(licen[cs]e|copying|unlicense|copyright)/i.test(n));
  const mit = texts.filter((n) => /mit/i.test(n));
  const chosen = /\bMIT\b/.test(license) && !/\bAND\b/.test(license) && mit.length ? mit : texts;
  return [...chosen, ...names.filter((n) => /^notice/i.test(n))];
}

export function notices() {
  const known = new Map(JSON.parse(cargo("metadata", "--format-version", "1")).packages.map((p) => [`${p.name} v${p.version}`, p]));
  const used = new Set();
  for (const name of ["trueline", "trueline-wasm"]) {
    // Every system, without what only runs during the build.
    const tree = cargo("tree", "-p", name, "--target", "all", "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}");
    for (const line of tree.split("\n")) used.add(line.split(" ").slice(0, 2).join(" "));
  }

  const byText = new Map();
  for (const key of [...used].filter(Boolean).sort()) {
    const p = known.get(key);
    if (!p) throw new Error(`Cargo does not know ${key}.`);
    // Our own.
    if (!p.source) continue;
    const folder = dirname(p.manifest_path);
    const files = filesOf(p, readdirSync(folder, { withFileTypes: true }).filter((f) => f.isFile()).map((f) => f.name).sort());
    const texts = files.map((f) => readFileSync(join(folder, f), "utf8"));
    if (!texts.length && MISSING[p.repository]) texts.push(own(MISSING[p.repository]));
    if (!texts.length) throw new Error(`${key} (${p.license}) has no licence text. Find it at ${p.repository}, and add it to npm/notices.`);
    const text = texts.map((t) => t.replaceAll("\r\n", "\n").trim()).join("\n\n");
    byText.set(text, [...(byText.get(text) ?? []), `${p.name} ${p.version} (${p.license})`]);
  }

  const parts = [...[...byText].map(([text, names]) => [names.join("\n"), text]), ...OTHERS.map(([name, file]) => [name, own(file).trim()])];
  const line = "=".repeat(80);
  return `Trueline has code from these projects in it. Each keeps its own licence.\n\n${parts.map(([names, text]) => `${line}\n${names}\n${line}\n\n${text}\n`).join("\n")}`;
}

if (process.argv[1] === import.meta.filename) process.stdout.write(notices());
