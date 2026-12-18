import { defineConfig } from "vite";
import { resolve } from "node:path";

// The sound effects live in public/sounds: Vite serves them at /sounds/*.wav in
// development and copies them into dist/ for the installer.
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1" },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    target: "chrome110",
    minify: "esbuild",
    sourcemap: false,
    emptyOutDir: true,
    rollupOptions: {
      input: {
        island: resolve(__dirname, "index.html"),
        settings: resolve(__dirname, "settings.html"),
        stage: resolve(__dirname, "stage.html"),
      },
    },
  },
});
