import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import path from "node:path";

// The Rust side embeds `dist/`, so the dev server must not be assumed at build
// time; `pnpm tauri dev` runs vite separately.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(__dirname, "./src") } },
  build: { outDir: "dist", emptyOutDir: true },
  server: { port: 1420, strictPort: true },
});
