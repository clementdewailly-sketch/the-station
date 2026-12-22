import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Interface servie par Tauri : port fixe, pas d'ouverture de navigateur.
export default defineConfig({
  root: "ui",
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
    sourcemap: false,
  },
});
