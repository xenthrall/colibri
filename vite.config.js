import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

/**
 * The styles of a component only exist once it is compiled. If the window asks
 * for them first, to a server that has just started, Tailwind receives the whole
 * component and fails. Here the component is compiled before.
 *
 * @returns {import("vite").Plugin}
 */
function compileBeforeStyles() {
  return {
    name: "colibri:compile-before-styles",
    apply: "serve",
    enforce: "pre",
    load: {
      filter: { id: /\.svelte\?.*type=style/ },
      async handler(id) {
        if (this.environment.mode !== "dev") return;
        const component = id.slice(0, id.indexOf("?"));
        if (!this.getModuleInfo(component)?.meta.svelte) {
          await this.environment.transformRequest(component);
        }
      },
    },
  };
}

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [compileBeforeStyles(), tailwindcss(), sveltekit()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
