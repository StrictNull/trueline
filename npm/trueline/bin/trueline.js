#!/usr/bin/env node
// Starts the program for this computer. It comes in a package of its own, which npm and Bun pick by system and processor.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { constants } from "node:os";
import { fileURLToPath } from "node:url";

const system = `${process.platform}-${process.arch}`;
const { optionalDependencies } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
const packages = Object.keys(optionalDependencies);

function stop(message) {
  console.error(`trueline: ${message}`);
  process.exit(2);
}

function find() {
  const name = packages.find((p) => p.endsWith(`-${system}`));
  if (!name) {
    const known = packages.map((p) => p.split("-").slice(-2).join("-")).join(", ");
    stop(`there is no version for ${system} yet. It runs on ${known}.`);
  }
  try {
    return createRequire(import.meta.url).resolve(`${name}/bin/trueline${process.platform === "win32" ? ".exe" : ""}`);
  } catch {
    stop(`the package ${name} is missing. It holds the program for this computer.
This happens when optional packages are left out, or when node_modules or the lock file comes from another system.
1. Install again without --omit=optional, --no-optional or a setting that does the same.
2. If that does not help, delete node_modules and the lock file, and install once more.`);
  }
}

// How to start it again, for the hints that the program prints.
const agent = process.env.npm_config_user_agent ?? "";
const [start, once] = agent.startsWith("bun") ? ["bunx", "bunx"] : agent.startsWith("pnpm") ? ["pnpm exec", "pnpm dlx"] : ["npx", "npx"];
// Without a place in the project, `npx trueline` finds nothing, so the hints need the whole name.
const isOnce = /[\\/](_npx|bunx-[^\\/]*|dlx(-[^\\/]*)?)[\\/]/.test(fileURLToPath(import.meta.url));
const command = isOnce ? `${once} @strictnull/trueline` : `${start} trueline`;

const child = spawn(find(), process.argv.slice(2), {
  stdio: "inherit",
  // For `check --render`, which runs in JavaScript.
  env: { ...process.env, TRUELINE_COMMAND: command, TRUELINE_RENDER: fileURLToPath(new URL("../render/index.mjs", import.meta.url)), TRUELINE_RUNTIME: process.execPath },
});
child.on("error", (e) => stop(`the program could not start. ${e.message}`));

// Wait for the program to finish instead of leaving it alone in the background.
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => child.kill(signal));
child.on("exit", (code, signal) => process.exit(signal ? 128 + constants.signals[signal] : code));
