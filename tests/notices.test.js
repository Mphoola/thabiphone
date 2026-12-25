// @vitest-environment node
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";

import { asText, complete, scriptPackages, textsOf } from "../scripts/notices.js";

let folder;
beforeEach(() => (folder = fs.mkdtempSync(path.join(os.tmpdir(), "notices-"))));
afterEach(() => fs.rmSync(folder, { recursive: true }));

const write = (name, text) => fs.writeFileSync(path.join(folder, name), text);
const one = (values) => ({ name: "a", version: "1", licence: "MIT", source: "https://a", authors: "", texts: [], ...values });

test("takes the MIT text of a choice, always the notices, and every text otherwise", () => {
  write("LICENSE-MIT", "mit");
  write("LICENSE-APACHE", "apache");
  write("NOTICE", "notice");
  write("README.md", "no");
  expect(textsOf(folder, "MIT OR Apache-2.0")).toEqual(["mit", "notice"]);
  expect(textsOf(folder, "MIT/Apache-2.0")).toEqual(["mit", "notice"]);
  expect(textsOf(folder, "MIT AND Apache-2.0")).toEqual(["apache", "mit", "notice"]);
});

test("gives a package without a file the usual text with its authors, and stops without one", () => {
  const [filled] = complete([one({ authors: "Ada" })]);
  expect(filled.texts[0]).toMatch(/^Copyright \(c\) Ada\n\nPermission is hereby granted/);
  expect(() => complete([one({ licence: "Secret" })])).toThrow("a 1 has no licence text (Secret)");
  expect(() => complete([one({ licence: "" })])).toThrow("none named");
});

test("names packages with the same text together", () => {
  const text = asText([one({ name: "b", texts: ["same"] }), one({ texts: ["same"] }), one({ name: "c", texts: ["other"] })]);
  expect(text.match(/same/g)).toHaveLength(1);
  expect(text).toMatch(/^a 1 \(MIT\)\n {2}https:\/\/a\nb 1/);
});

test("finds the packages of bundled files once each", () => {
  const root = path.resolve("node_modules");
  const found = scriptPackages([
    `\0${root}/vue/dist/a.js`,
    `${root}/vue/dist/b.js`,
    `${root}/@vue/shared/dist/c.js`,
    "/project/src/App.vue",
  ]);
  expect(found.map(({ name }) => name)).toEqual(["vue", "@vue/shared"]);
  expect(found[0].texts[0]).toContain("Permission is hereby granted");
});
