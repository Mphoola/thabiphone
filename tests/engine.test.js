// @vitest-environment node
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";

import { ADB, PACKAGE, checksumOfFile, checksumOfFolder, prepare } from "../scripts/engine.js";

let folder;
let places;
let pinned;

beforeEach(() => {
  folder = fs.mkdtempSync(path.join(os.tmpdir(), "thabiphone-engine-"));
  const unpacked = path.join(folder, "unpacked");
  fs.mkdirSync(path.join(unpacked, "bin"), { recursive: true });
  fs.writeFileSync(path.join(unpacked, "emulator"), "program", { mode: 0o755 });
  fs.writeFileSync(path.join(unpacked, "bin/spare"), "not needed");
  fs.copyFileSync("/usr/bin/true", path.join(unpacked, "bin/tool"));
  execFileSync("/usr/bin/codesign", ["--remove-signature", path.join(unpacked, "bin/tool")]);
  fs.writeFileSync(path.join(unpacked, "NOTICE.txt"), "licences");
  const tools = path.join(folder, "tools");
  fs.mkdirSync(path.join(tools, "licences"), { recursive: true });
  fs.writeFileSync(path.join(tools, "adb"), "adb", { mode: 0o755 });
  fs.writeFileSync(path.join(tools, "licences/adb-NOTICE"), "licence of adb");
  execFileSync("/usr/bin/ditto", ["-c", "-k", tools, path.join(folder, "adb.zip")]);
  places = {
    engine: { archive: path.join(folder, "engine.zip"), unpacked },
    adb: { archive: path.join(folder, "adb.zip"), unpacked: tools },
    target: path.join(folder, "engine"),
  };
  const engine = {
    version: "1.2.3",
    source: "https://example.org/run",
    sha256: "0".repeat(64),
    unpackedSha256: checksumOfFolder(unpacked),
    leftOut: ["bin/spare"],
    toSign: ["bin/tool"],
  };
  const adb = {
    version: "4.5.6",
    source: "https://example.org/adb",
    sha256: checksumOfFile(places.adb.archive),
    unpackedSha256: checksumOfFolder(tools),
  };
  pinned = { engine, adb };
});

afterEach(() => fs.rmSync(folder, { recursive: true }));

const read = (name) => fs.readFileSync(path.join(places.target, name), "utf8");

test("prepares the engine without the parts that are left out", () => {
  prepare({ ...places, pinned });

  expect(read("emulator/emulator")).toBe("program");
  expect(fs.statSync(path.join(places.target, "emulator/emulator")).mode & 0o111).not.toBe(0);
  expect(read("emulator/NOTICE.txt")).toBe("licences");
  expect(fs.existsSync(path.join(places.target, "emulator/bin/spare"))).toBe(false);
  const isSigned = (root) => spawnSync("/usr/bin/codesign", ["--verify", path.join(root, "bin/tool")]).status === 0;
  expect(isSigned(places.engine.unpacked)).toBe(false);
  expect(isSigned(path.join(places.target, "emulator"))).toBe(true);
  // The source stays complete.
  expect(fs.existsSync(path.join(places.engine.unpacked, "bin/spare"))).toBe(true);
  expect(fs.statSync(path.join(places.target, "platforms")).isDirectory()).toBe(true);
  expect(fs.statSync(path.join(places.target, "platform-tools/adb")).mode & 0o111).not.toBe(0);
  expect(read("platform-tools/licences/adb-NOTICE")).toBe("licence of adb");
  expect(JSON.parse(read("engine.json"))).toMatchObject({
    version: "1.2.3",
    packageSha256: pinned.engine.sha256,
    adb: { version: "4.5.6", packageSha256: pinned.adb.sha256 },
  });
});

test("refuses changed files and keeps the engine that is there", () => {
  prepare({ ...places, pinned });

  fs.writeFileSync(path.join(places.engine.unpacked, "emulator"), "changed");
  expect(() => prepare({ ...places, pinned })).toThrow("not the expected package");
  fs.writeFileSync(places.engine.archive, "a wrong download");
  expect(() => prepare({ ...places, pinned })).toThrow(checksumOfFile(places.engine.archive));

  fs.rmSync(places.engine.archive);
  fs.writeFileSync(path.join(places.engine.unpacked, "emulator"), "program");
  fs.writeFileSync(places.adb.archive, "another adb");
  expect(() => prepare({ ...places, pinned })).toThrow(checksumOfFile(places.adb.archive));

  expect(read("emulator/emulator")).toBe("program");
  expect(read("platform-tools/adb")).toBe("adb");
  expect(fs.readdirSync(folder).sort()).toEqual(["adb.zip", "engine", "tools", "unpacked"]);
});

test("says which package is missing", () => {
  for (const name of ["engine", "adb"]) {
    const nothing = path.join(folder, `no-${name}`);
    const missing = { ...places, [name]: { archive: nothing, unpacked: nothing } };
    expect(() => prepare({ ...missing, pinned })).toThrow(nothing);
  }
});

test("the real packages are pinned and the engine keeps its licences", () => {
  for (const { sha256, unpackedSha256 } of [PACKAGE, ADB]) {
    expect(sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(unpackedSha256).toMatch(/^[0-9a-f]{64}$/);
  }
  expect(PACKAGE.leftOut.filter((name) => /notice|licen|provenance|manifest/i.test(name))).toEqual([]);
});
