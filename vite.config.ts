import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { resolve } from "path";

// Tauri expects a fixed port and works best with these settings.
// https://v2.tauri.app/start/frontend/vite/
export default defineConfig(async () => ({
  plugins: [react()],
  resolve: {
    alias: {
      "@shared": resolve(__dirname, "src/shared"),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    outDir: "dist",
    rollupOptions: {
      input: {
        dashboard: resolve(__dirname, "index-dashboard.html"),
        "quick-access": resolve(__dirname, "index-quick-access.html"),
        "quick-save": resolve(__dirname, "index-quick-save.html"),
      },
    },
  },
}));
