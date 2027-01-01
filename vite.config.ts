import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

/** Un guillemet français ne se retrouve jamais seul en bout de ligne : ses espaces deviennent insécables. */
const quotes: Plugin = {
  name: "guillemets",
  enforce: "pre",
  transform: (code, id) => (/\/ui\/src\/.*\.(svelte|ts)$/.test(id) && /« | »/.test(code) ? { code: code.replaceAll("« ", "«\u00a0").replaceAll(" »", "\u00a0»"), map: null } : undefined),
};

/** Ce qu'il faut à l'iPhone pour installer la page comme une app (version web seulement). */
const install: Plugin = {
  name: "installation-web",
  transformIndexHtml: (html) =>
    html
      .replace("initial-scale=1.0", "initial-scale=1.0, viewport-fit=cover")
      .replaceAll('href="/', 'href="./')
      .replace(
        "</head>",
        `  <link rel="manifest" href="./manifest.webmanifest" />
    <link rel="apple-touch-icon" href="./icone-180.png" />
    <meta name="apple-mobile-web-app-title" content="The Station" />
    <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent" />
    <meta name="theme-color" content="#0f131d" />
    <meta name="referrer" content="no-referrer" />
    <meta name="robots" content="noindex" />
    <meta http-equiv="Content-Security-Policy" content="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; img-src 'self' data: blob: https://raw.githubusercontent.com https://enka.network https://static.wikia.nocookie.net https://act.hoyoverse.com https://act-webstatic.hoyoverse.com https://act-upload.hoyoverse.com https://webstatic.hoyoverse.com https://uploadstatic.mihoyo.com; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src 'self' https://raw.githubusercontent.com" />
  </head>`,
      ),
};

// Interface servie par Tauri : port fixe, pas d'ouverture de navigateur.
// Avec --mode web : la version iPhone, préparée par tools/web/construire.mjs.
export default defineConfig(({ mode }) => ({
  root: "ui",
  base: mode === "web" ? "./" : "/",
  ...(mode === "web" ? { publicDir: "../target/web/public" } : {}),
  plugins: [quotes, svelte(), ...(mode === "web" ? [install] : [])],
  worker: { format: "es" },
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: mode === "web" ? "../dist-web" : "../dist",
    emptyOutDir: true,
    target: mode === "web" ? ["es2022", "safari16.4"] : "es2022",
    sourcemap: false,
  },
}));
