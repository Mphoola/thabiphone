import vue from "@vitejs/plugin-vue";
import { defineConfig } from "vitest/config";

import { notices } from "./scripts/notices.js";

export default defineConfig({
  plugins: [vue(), notices()],
  // Keep Rust compiler errors visible in the terminal.
  clearScreen: false,
  server: {
    // Tauri expects this exact address, see devUrl in tauri.conf.json.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  // The oldest supported macOS, 14.5, ships Safari 17.5.
  build: { target: "safari17.5" },
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.js"],
  },
});
