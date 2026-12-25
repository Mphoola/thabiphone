// Collects the licence notices of the packages that a build puts into
// ThabiPhone, for the page in Settings. A Vite plugin: the page imports
// "virtual:notices" when the person opens the list.
//
// The JavaScript packages are those that Vite read for the page. The Rust ones are
// those that Cargo links for this computer. A package without a known licence
// stops the build.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const project = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const NAME = "virtual:notices";
const PLACE = "NOTICES_OF_THE_PACKAGES";
const FILE = /^(licen[sc]e|copying|copyright|notice|unlicense)/i;

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

/** The licence files of a package. Of a choice with MIT, only MIT and notices. */
export function textsOf(folder, licence) {
  const files = fs
    .readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && FILE.test(entry.name))
    .map((entry) => entry.name)
    .sort();
  const choice = /\bOR\b|\//.test(licence) && !/\bAND\b/.test(licence) && files.some((name) => /mit/i.test(name));
  return files
    .filter((name) => !choice || /mit|notice|copyright/i.test(name))
    .map((name) => fs.readFileSync(path.join(folder, name), "utf8").replace(/\r/g, "").trim())
    .filter(Boolean);
}

/** Packages with their texts. Those without a file get the usual text of their licence. */
export function complete(packages) {
  const usual = (id, words) =>
    packages.flatMap((one) => (one.licence === id ? one.texts : [])).find((text) => words.test(text));
  return packages.map((one) => {
    if (one.texts.length) return one;
    const text = /\bMIT\b/.test(one.licence)
      ? MIT
      : one.licence === "Apache-2.0"
        ? usual("Apache-2.0", /Apache License\s+Version 2\.0/)
        : one.licence === "MPL-2.0"
          ? usual("MPL-2.0", /Mozilla Public License Version 2\.0/i)
          : one.licence === "BSD-3-Clause"
            ? usual("BSD-3-Clause", /Redistribution and use/)
            : one.licence === "BSL-1.0"
              ? usual("BSL-1.0", /Boost Software License/i)
              : null;
    if (!text) throw new Error(`${one.name} ${one.version} has no licence text (${one.licence || "none named"})`);
    return { ...one, texts: [`Copyright (c) ${one.authors || `the authors of ${one.name}`}\n\n${text}`] };
  });
}

/** One long text. Packages that share a licence text are named together above it. */
export function asText(packages) {
  const groups = new Map();
  for (const one of packages) {
    const text = one.texts.join("\n\n");
    if (!groups.has(text)) groups.set(text, []);
    groups.get(text).push(`${one.name} ${one.version} (${one.licence})\n  ${one.source}`);
  }
  return [...groups].map(([text, names]) => `${names.sort().join("\n")}\n\n${text}`).join(`\n\n${"-".repeat(60)}\n\n`);
}

function rustPackages() {
  const run = (program, ...values) =>
    execFileSync(program, values, { cwd: path.join(project, "src-tauri"), encoding: "utf8", maxBuffer: 2 ** 28 });
  const host = run("rustc", "-vV").match(/^host: (.+)$/m)[1];
  const data = JSON.parse(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", host));
  const packages = new Map(data.packages.map((one) => [one.id, one]));
  const nodes = new Map(data.resolve.nodes.map((one) => [one.id, one]));
  // Not what only builds or tests ThabiPhone, nor macros, which run while building.
  const linked = new Set();
  const open = [data.resolve.root];
  while (open.length) {
    const id = open.pop();
    if (linked.has(id)) continue;
    linked.add(id);
    for (const { pkg, dep_kinds: kinds } of nodes.get(id).deps) {
      const macro = packages.get(pkg).targets.some((target) => target.kind.includes("proc-macro"));
      if (!macro && kinds.some(({ kind }) => kind === null)) open.push(pkg);
    }
  }
  linked.delete(data.resolve.root);
  const library = path.join(run("rustc", "--print", "sysroot").trim(), "share/doc/rust");
  const standard = ["COPYRIGHT", "LICENSE-MIT"].map((name) => path.join(library, name)).filter(fs.existsSync);
  return [
    {
      name: "Rust standard library",
      version: run("rustc", "--version").split(" ")[1],
      licence: "MIT OR Apache-2.0",
      source: "https://github.com/rust-lang/rust",
      authors: "The Rust Project Contributors",
      texts: standard.map((file) => fs.readFileSync(file, "utf8").trim()),
    },
    ...[...linked].map((id) => {
      const { name, version, license, repository, authors, manifest_path: manifest } = packages.get(id);
      return {
        name,
        version,
        licence: license ?? "",
        source: repository ?? `https://crates.io/crates/${name}`,
        authors: authors.map((author) => author.replace(/\s*<.*>/, "")).join(", "),
        texts: textsOf(path.dirname(manifest), license ?? ""),
      };
    }),
  ];
}

/** The packages that these files belong to. */
export function scriptPackages(files) {
  const folders = new Set();
  for (const file of files) {
    const [, folder] = file.replace(/^\0/, "").replaceAll("\\", "/").match(/^(.*\/node_modules\/(?:@[^/]+\/)?[^/]+)\//) ?? [];
    if (folder) folders.add(folder);
  }
  return [...folders].map((folder) => {
    const { name, version, license = "", author } = JSON.parse(
      fs.readFileSync(path.join(folder, "package.json"), "utf8"),
    );
    return {
      name,
      version,
      licence: license,
      source: `https://www.npmjs.com/package/${name}`,
      authors: (typeof author === "string" ? author : author?.name)?.replace(/\s*<.*/, "") ?? "",
      texts: textsOf(folder, license),
    };
  });
}

export function notices() {
  let building = false;
  return {
    name: "thabiphone-notices",
    configResolved(config) {
      building = config.command === "build";
    },
    resolveId: (id) => (id === NAME ? `\0${NAME}` : null),
    load(id) {
      if (id !== `\0${NAME}`) return null;
      return `export default ${JSON.stringify(building ? PLACE : "Only a built ThabiPhone has this list.")};`;
    },
    // Only now is it known which packages are inside.
    generateBundle(_, bundle) {
      const chunks = Object.values(bundle).filter((one) => one.type === "chunk");
      const packages = complete([...scriptPackages([...this.getModuleIds()]), ...rustPackages()]);
      const place = new RegExp(`(["'\`])${PLACE}\\1`);
      const chunk = chunks.find((one) => place.test(one.code));
      if (!chunk) throw new Error("The page with the licence notices is missing");
      chunk.code = chunk.code.replace(place, () => JSON.stringify(asText(packages)));
      this.info?.(`Licence notices of ${packages.length} packages`);
    },
  };
}
