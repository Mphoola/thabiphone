// Builds the home app of a desktop phone with the tools of an installed Android
// SDK, for the installer. No Gradle and no download.
//
// The key that signs it stays on this computer, outside the project. A phone
// only accepts a new version from the same key, so keep that folder.
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const project = fileURLToPath(new URL("..", import.meta.url));
const source = join(project, "android/home");
const target = join(project, "src-tauri/home.apk");
const sdk = process.env.ANDROID_HOME ?? join(homedir(), "Library/Android/sdk");
const keys = join(homedir(), ".thabiphone");

const newest = (folder, pattern) =>
  readdirSync(folder)
    .filter((name) => pattern.test(name))
    .sort((one, other) => one.localeCompare(other, "en", { numeric: true }))
    .at(-1);
const tools = join(sdk, "build-tools", newest(join(sdk, "build-tools"), /^[\d.]+$/));
const platform = join(sdk, "platforms/android-34/android.jar");

const run = (program, ...values) => execFileSync(program, values, { stdio: ["ignore", "inherit", "inherit"] });

function key() {
  const store = join(keys, "home.keystore");
  const secret = join(keys, "home.password");
  if (!existsSync(store)) {
    mkdirSync(keys, { recursive: true, mode: 0o700 });
    writeFileSync(secret, randomBytes(24).toString("hex"), { mode: 0o600 });
    run(
      "keytool", "-genkeypair", "-keystore", store, "-storepass:file", secret, "-alias", "home",
      "-keyalg", "RSA", "-keysize", "3072", "-validity", "20000", "-dname", "CN=ThabiPhone",
    );
  }
  return { store, secret };
}

const work = mkdtempSync(join(tmpdir(), "thabiphone-home-"));
try {
  const at = (name) => join(work, name);
  const files = readdirSync(join(source, "src/com/thabiphone/home")).map((name) =>
    join(source, "src/com/thabiphone/home", name),
  );
  run("javac", "--release", "17", "-Xlint:-options", "-cp", platform, "-d", at("classes"), ...files);
  const classes = readdirSync(at("classes/com/thabiphone/home")).map((name) =>
    join(at("classes/com/thabiphone/home"), name),
  );
  run(join(tools, "d8"), "--release", "--min-api", "34", "--lib", platform, "--output", work, ...classes);
  run(join(tools, "aapt2"), "compile", "--dir", join(source, "res"), "-o", at("res.zip"));
  run(
    join(tools, "aapt2"), "link", "--manifest", join(source, "AndroidManifest.xml"), "-I", platform,
    "-o", at("plain.apk"), at("res.zip"),
  );
  run("zip", "-q", "-j", at("plain.apk"), at("classes.dex"));
  run(join(tools, "zipalign"), "-f", "-p", "4", at("plain.apk"), at("aligned.apk"));
  const { store, secret } = key();
  run(
    join(tools, "apksigner"), "sign", "--ks", store, "--ks-pass", `file:${secret}`, "--out", target,
    at("aligned.apk"),
  );
  rmSync(`${target}.idsig`, { force: true });
  console.log(`Home app ready (${readFileSync(target).length} bytes)`);
} finally {
  rmSync(work, { recursive: true, force: true });
}
