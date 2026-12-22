import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vitest/config";
import { DEFAULT_PORT, PAGE } from "./server/paths.ts";

const backend = `http://127.0.0.1:${DEFAULT_PORT}`;

export default defineConfig({
  root: "page",
  plugins: [tailwindcss()],
  build: { outDir: PAGE, emptyOutDir: true, assetsInlineLimit: 0 },
  // In development, Vite serves the page, and a running MixChat serves the room.
  // That server refuses other origins, so the proxy sends its own.
  server: { proxy: { "/api": { target: backend, changeOrigin: true, headers: { origin: backend } } } },
  test: { root: ".", include: ["tests/*.test.ts"] },
});
