import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test } from "vitest";

import { getPlatformInfo, updateSettings } from "../src/services/backend.js";

afterEach(clearMocks);

test("sends the theme under the name the Rust command expects", async () => {
  const calls = [];
  mockIPC((command, args) => {
    calls.push([command, args]);
    return { theme: "dark" };
  });

  await updateSettings({ theme: "dark" });

  expect(calls).toEqual([["update_settings", { theme: "dark" }]]);
});

test("keeps the code and message of a Rust error", async () => {
  mockIPC(() => Promise.reject({ code: "platform", message: "No chip name" }));

  await expect(getPlatformInfo()).rejects.toMatchObject({
    name: "BackendError",
    code: "platform",
    message: "No chip name",
  });
});

test("turns a plain text failure from Tauri into the same kind of error", async () => {
  mockIPC(() => Promise.reject("command not found"));

  await expect(getPlatformInfo()).rejects.toMatchObject({
    code: "unknown",
    message: "command not found",
  });
});
