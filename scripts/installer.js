// Builds the installer for Macs with Apple Silicon: npm run installer
//
// Only this script packs the engine into ThabiPhone. A normal build would fail
// on a computer without the engine, because Tauri insists on packed folders.

import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { prepareEngine } from "./engine.js";

const project = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

try {
  if (process.platform !== "darwin" || process.arch !== "arm64") {
    throw new Error("The installer can only be built on a Mac with Apple Silicon.");
  }
  // Checks every file, so that nothing changed gets into the installer.
  prepareEngine();
  if (!fs.existsSync(path.join(project, "src-tauri/home.apk"))) {
    throw new Error("The desktop's home app is missing. Run: npm run home");
  }
} catch (error) {
  console.error(error.message);
  process.exit(1);
}

const options = ["build", "--config", "src-tauri/tauri.installer.json"];
const { status } = spawnSync("npx", ["tauri", ...options, ...process.argv.slice(2)], {
  cwd: project,
  stdio: "inherit",
  env: {
    ...process.env,
    // Rust writes the paths of its source files into the program.
    RUSTFLAGS: `--remap-path-prefix=${os.homedir()}=/build`,
  },
});
if (status !== 0) process.exit(status ?? 1);

// Tauri's own disk image goes through Finder, which can keep it from finishing.
const bundle = path.join(project, "src-tauri/target/release/bundle");
const { version } = JSON.parse(fs.readFileSync(path.join(project, "src-tauri/tauri.conf.json"), "utf8"));
const image = path.join(bundle, `ThabiPhone_${version}_aarch64.dmg`);
const content = fs.mkdtempSync(path.join(bundle, "dmg-"));
try {
  // A temporary folder is private, and the disk image keeps that.
  fs.chmodSync(content, 0o755);
  const app = path.join(bundle, "macos/ThabiPhone.app");
  execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", app], { stdio: "inherit" });
  // A clone takes no space.
  execFileSync("/bin/cp", ["-cR", app, content]);
  fs.symlinkSync("/Applications", path.join(content, "Applications"));
  const options = ["create", "-volname", "ThabiPhone", "-srcfolder", content, "-format", "UDZO", "-ov", image];
  execFileSync("/usr/bin/hdiutil", options, { stdio: "inherit" });
} finally {
  fs.rmSync(content, { recursive: true });
}
