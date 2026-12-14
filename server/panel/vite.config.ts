import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Built into blopctl (include_dir of dist/, ADR-0020). `npm run dev` proxies /api to a local `blopctl panel serve`.
export default defineConfig({
  plugins: [svelte()],
  server: {
    port: 5174,
    proxy: { "/api": { target: "http://127.0.0.1:8490", changeOrigin: false } },
    fs: { allow: ["..", "../../app/src/lib/design", "../../app/src/lib/components"] },
  },
  build: { target: "es2022", assetsInlineLimit: 0, chunkSizeWarningLimit: 600 },
  test: { include: ["src/**/*.test.ts"] },
});
