import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  build: {
    target: "es2022",
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    // Transform the interface while the Rust side is still starting, so the window does not wait for it.
    warmup: {
      clientFiles: ["./src/main.ts", "./src/**/*.svelte"],
    },
    watch: {
      // Only the interface sources need watching. `.cache` holds the native test builds (tens of
      // thousands of files): crawling it at start-up kept the dev server busy for minutes.
      ignored: ["**/src-tauri/**", "**/.cache/**", "**/dist/**"],
    },
  },
});

