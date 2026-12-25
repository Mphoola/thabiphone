// Prepares ThabiPhone's Android engine and adb for Windows in src-tauri/engine:
// npm run engine:windows -- <engine package> <its SHA-256> <folder with adb>
//
// Like engine.js it downloads nothing. See docs/windows.md for the packages.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { checksumOfFile } from "./engine.js";

/** Parts that ThabiPhone does not need, for the reasons that engine.js gives. */
const LEFT_OUT = [
  "qemu/windows-x86_64/qemu-system-x86_64.exe",
  ...["aarch64", "armel", "i386"].flatMap((name) => [
    `qemu/windows-x86_64/qemu-system-${name}.exe`,
    `qemu/windows-x86_64/qemu-system-${name}-headless.exe`,
  ]),
  "lib64/qt/lib/Qt6WebEngineCoreAndroidEmu.dll",
  "lib64/qt/resources/qtwebengine_devtools_resources.pak",
  "lib64/qt/bin/qtwebengine_devtools_resources.pak",
  "lib64/gles_mesa/mesa_opengl32.dll",
  "lib64/vulkan/glslangValidator.exe",
  "lib/flatbuffers.lib",
  "libprotobuf.lib",
  "resources/Toren1BD.obj",
  "resources/Toren1BD_Decor.png",
  "resources/Toren1BD_Main.png",
  "netsim.exe",
  "nimble_bridge.exe",
  "qsn.exe",
];

const project = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

try {
  const [archive, sha256, adb] = process.argv.slice(2);
  if (!adb) throw new Error("Usage: npm run engine:windows -- <engine package> <its SHA-256> <folder with adb>");
  const found = checksumOfFile(archive);
  if (found !== sha256) throw new Error(`${archive} is not the expected package.\n  found ${found}`);
  if (!fs.existsSync(path.join(adb, "adb.exe"))) throw new Error(`There is no adb.exe in ${adb}`);

  const target = path.join(project, "src-tauri/engine");
  fs.rmSync(target, { recursive: true, force: true });
  fs.mkdirSync(path.join(target, "platforms"), { recursive: true });
  // Windows' own tar also reads zip files. The one of Git does not.
  execFileSync(path.join(process.env.SystemRoot, "System32/tar.exe"), ["-xf", path.resolve(archive), "-C", target]);
  // Fails for a name that does not exist, so the list stays correct.
  for (const name of LEFT_OUT) fs.rmSync(path.join(target, "emulator", name));
  fs.cpSync(adb, path.join(target, "platform-tools"), { recursive: true });
  // The engine only starts next to this folder and platform-tools.
  fs.writeFileSync(path.join(target, "platforms/README.txt"), "The engine needs this folder. It stays empty.\n");

  const about = fs.readFileSync(path.join(target, "emulator/source.properties"), "utf8");
  const version = /^Pkg\.Revision=(.+)$/m.exec(about)?.[1].trim();
  if (!version) throw new Error("The engine does not state its version");
  const description = { version, packageSha256: sha256, leftOut: LEFT_OUT, adb: { source: "https://packages.msys2.org" } };
  fs.writeFileSync(path.join(target, "engine.json"), `${JSON.stringify(description, null, 2)}\n`);
  console.log(`Engine ${version} and adb are ready in ${target}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
