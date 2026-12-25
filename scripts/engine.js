// Prepares ThabiPhone's own Android engine and adb in src-tauri/engine:
// npm run engine
//
// Both are built from public source by GitHub Actions. This script never
// downloads anything. It takes the packages that were downloaded before, or the
// same packages already unpacked, and checks them before it uses them.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const project = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export const PACKAGE = {
  version: "35.3.8",
  source: "https://github.com/Mphoola/thabiphone-engine/actions/runs/51795407216",
  file: "sdk-repo-darwin_aarch64-emulator-3.zip",
  sha256: "e8bafc8c6ce79d570c10a3ff128be4ce6e93288adc4a2e802b2f3cac614eecb5",
  // Of the package once it is unpacked, see checksumOfFolder.
  unpackedSha256: "09e3818c5051953f21055c567f6af36155f8212475a72e4e14e295f8a0f0f91e",
  leftOut: [
    // ThabiPhone shows Android itself, so it only needs the headless program.
    "qemu/darwin-aarch64/qemu-system-aarch64",
    // For 32-bit Android, which no image here uses.
    "qemu/darwin-aarch64/qemu-system-armel",
    "qemu/darwin-aarch64/qemu-system-armel-headless",
    // Tools and leftovers of the build.
    "lib64/vulkan/glslangValidator",
    "lib/libflatbuffers.a",
    // The room that a virtual camera shows. ThabiPhone's devices have none.
    "resources/Toren1BD.mtl",
    "resources/Toren1BD.obj",
    "resources/Toren1BD.posters",
    "resources/Toren1BD_Decor.png",
    "resources/Toren1BD_Main.png",
    // Extra programs around the simulated network. Android's Bluetooth, Wi-Fi
    // and internet work without them, but not without netsimd.
    "netsim",
    "netsim-ui",
    "nimble_bridge",
    "qsn",
    // Drawing with the processor. ThabiPhone never uses it.
    "lib64/gles_angle/libswiftshader_libEGL.dylib",
    "lib64/gles_angle/libswiftshader_libGLESv2.dylib",
    "lib64/gles_angle/libvk_swiftshader.dylib",
    "lib64/gles_angle/vk_swiftshader_icd.json",
    "lib64/vulkan/libvk_swiftshader.dylib",
    "lib64/vulkan/vk_swiftshader_icd.json",
  ],
  // macOS ends a program without a signature at once, and these have none. The
  // engine checks and resizes disks with them.
  toSign: [
    "bin64/e2fsck",
    "bin64/fsck.ext4",
    "bin64/mkfs.ext4",
    "bin64/resize2fs",
    "bin64/tune2fs",
  ],
};

export const ADB = {
  version: "37.0.1-android-tools",
  source: "https://github.com/Mphoola/thabiphone-engine/actions/runs/51409063680",
  file: "adb-darwin-aarch64.zip",
  sha256: "691d0eb2105f3cf7dce37ae255e478228c9aeb9cdd64401e48cee250c141273f",
  // Covers the program, its licences and the list of its sources.
  unpackedSha256: "ee38b11f53db7bf1cadca47d5e096079c0cb9b0955ca516b757a8b66e585dd7a",
};

// Covers both, prepared as below. It changes with every change of the lists above.
const PREPARED = "2c2772e7c8cb1b6e60e2a34ac54e86f8050b8e254ec71369a5636903c0e08c91";

export function checksumOfFile(file) {
  const hash = createHash("sha256");
  const buffer = Buffer.alloc(1024 * 1024);
  const handle = fs.openSync(file, "r");
  try {
    for (let size; (size = fs.readSync(handle, buffer)) > 0; ) hash.update(buffer.subarray(0, size));
  } finally {
    fs.closeSync(handle);
  }
  return hash.digest("hex");
}

/** Covers the name and content of every file, and whether it can be run. */
export function checksumOfFolder(folder) {
  const hash = createHash("sha256");
  const names = fs.readdirSync(folder, { recursive: true }).map((name) => name.split(path.sep).join("/"));
  for (const name of names.sort()) {
    const file = path.join(folder, name);
    const info = fs.lstatSync(file);
    if (info.isSymbolicLink()) hash.update(`link ${name} ${fs.readlinkSync(file)}\n`);
    else if (info.isFile()) {
      hash.update(`${info.mode & 0o100 ? "program" : "file"} ${name} ${checksumOfFile(file)}\n`);
    }
  }
  return hash.digest("hex");
}

function check(what, found, expected) {
  if (found !== expected) {
    throw new Error(`${what} is not the expected package.\n  expected ${expected}\n  found    ${found}`);
  }
}

/** Puts a checked package into `folder`. Its archive is unpacked in `into`. */
function unpack({ archive, unpacked }, pinned, folder, into) {
  if (fs.existsSync(archive)) {
    check(archive, checksumOfFile(archive), pinned.sha256);
    // Keeps permissions and signatures.
    execFileSync("/usr/bin/ditto", ["-x", "-k", archive, into]);
    check("The unpacked package", checksumOfFolder(folder), pinned.unpackedSha256);
  } else if (fs.existsSync(unpacked)) {
    check(unpacked, checksumOfFolder(unpacked), pinned.unpackedSha256);
    fs.cpSync(unpacked, folder, {
      recursive: true,
      verbatimSymlinks: true,
      mode: fs.constants.COPYFILE_FICLONE,
    });
  } else {
    throw new Error(`A package is missing. Expected it at ${archive}`);
  }
}

const describe = ({ version, source, sha256, leftOut }) => ({ version, source, packageSha256: sha256, leftOut });

/**
 * Puts the engine and adb into `target`. What is already there stays as it is
 * until the new one is complete.
 */
export function prepare({ engine, adb, target, pinned = { engine: PACKAGE, adb: ADB } }) {
  const [next, old] = [`${target}.new`, `${target}.old`];
  fs.rmSync(next, { recursive: true, force: true });
  fs.mkdirSync(next, { recursive: true });
  try {
    // The engine's archive holds one folder, and that of adb holds files.
    const emulator = path.join(next, "emulator");
    unpack(engine, pinned.engine, emulator, next);
    const tools = path.join(next, "platform-tools");
    unpack(adb, pinned.adb, tools, tools);

    // Fails for a name that does not exist, so the list stays correct.
    for (const name of pinned.engine.leftOut) fs.rmSync(path.join(emulator, name), { recursive: true });
    for (const name of pinned.engine.toSign) {
      execFileSync("/usr/bin/codesign", ["--sign", "-", path.join(emulator, name)], { stdio: "pipe" });
    }
    // The engine only starts next to this folder and platform-tools.
    fs.mkdirSync(path.join(next, "platforms"));
    fs.writeFileSync(path.join(next, "platforms/README.txt"), "The engine needs this folder. It stays empty.\n");
    const description = { ...describe(pinned.engine), adb: describe(pinned.adb) };
    fs.writeFileSync(path.join(next, "engine.json"), `${JSON.stringify(description, null, 2)}\n`);
  } catch (error) {
    fs.rmSync(next, { recursive: true, force: true });
    throw error;
  }

  fs.rmSync(old, { recursive: true, force: true });
  if (fs.existsSync(target)) fs.renameSync(target, old);
  fs.renameSync(next, target);
  fs.rmSync(old, { recursive: true, force: true });
}

export function prepareEngine() {
  const trial = path.join(project, "src-tauri/target/engine-trial");
  const target = path.join(project, "src-tauri/engine");
  const engine = { archive: path.join(trial, "download", PACKAGE.file), unpacked: path.join(trial, "sdk/emulator") };
  // Cleaning the build folder takes the packages away. A complete engine is as good.
  const missing = !fs.existsSync(engine.archive) && !fs.existsSync(engine.unpacked);
  if (missing && fs.existsSync(target)) {
    check("The packages are missing, and the prepared engine", checksumOfFolder(target), PREPARED);
    console.log(`Engine ${PACKAGE.version} was ready in ${target}`);
    return;
  }
  prepare({
    engine,
    adb: { archive: path.join(trial, "adb/download", ADB.file), unpacked: path.join(trial, "adb/unpacked") },
    target,
  });
  console.log(`Engine ${PACKAGE.version} and adb ${ADB.version} are ready in ${target}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    prepareEngine();
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
