import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Built into blopctl (include_dir of dist/, ADR-0020). `npm run dev` proxies /api to a local `blopctl panel serve`.
export default defineConfig({
  plugins: [svelte()],
  // One tsconfig for every file, also the launcher's packIcon.ts: its own tsconfig extends a package
  // the panel does not install (CI builds the panel without the launcher's node_modules).
  tsconfig: "./tsconfig.json",
  server: {
    port: 5174,
    proxy: { "/api": { target: "http://127.0.0.1:8490", changeOrigin: false } },
    fs: { allow: ["..", "../../app/src/lib/design"] },
  },
  build: { target: "es2022", assetsInlineLimit: 0, chunkSizeWarningLimit: 600 },
  test: { include: ["src/**/*.test.ts"] },
});
