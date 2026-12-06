import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: {
      "@": "/src",
    },
  },
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
    preTransformRequests: false,
    watch: {
      ignored: [
        "**/node_modules/**",
        "**/.codex-*/**",
        "**/.claude/**",
        "**/.git/**",
        "**/dist/**",
        "**/src-tauri/**",
        "**/*.log",
        "**/*.rs",
      ],
    },
  },
  // 预构建常用依赖
  optimizeDeps: {
    include: [
      "vue",
      "pinia",
      "@vueuse/core",
      "@tauri-apps/plugin-dialog",
      "@tauri-apps/plugin-updater",
    ],
    noDiscovery: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    // The desktop CSP allows fonts served by the app's origin.
    assetsInlineLimit: (filePath) => /\.woff2?$/i.test(filePath) ? false : undefined,
    target: ["es2022", "chrome124", "safari17"],
  },
});
