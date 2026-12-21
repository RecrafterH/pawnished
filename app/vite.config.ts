import { readFileSync } from "node:fs";
import { defineConfig, type Plugin } from "vite";

/**
 * The headers the hosted page is served with, from the host's own file, so
 * that a local preview of the build is held to the same rules.
 */
const hosted: { headers: { headers: { key: string; value: string }[] }[] } = JSON.parse(
  readFileSync(new URL("./vercel.json", import.meta.url), "utf8"),
);
const HEADERS = Object.fromEntries(
  hosted.headers.flatMap(({ headers }) => headers.map(({ key, value }) => [key, value])),
);

/**
 * Has the project page fetch the game's scripts while the visitor reads it,
 * at the lowest priority, so that "Play now" opens from the cache. It is
 * the larger part of the site, mostly the game engine.
 */
function readyTheGame(): Plugin {
  return {
    name: "ready-the-game",
    apply: "build",
    transformIndexHtml: {
      order: "post",
      handler(_html, { path, bundle }) {
        if (path !== "/index.html" || !bundle) return;
        const chunks = Object.values(bundle).filter((file) => file.type === "chunk");
        const game = chunks.find((chunk) => chunk.facadeModuleId?.endsWith("/play/index.html"));
        if (!game) return;
        // The game's own script and every one it imports, each once.
        const wanted = new Set<string>();
        const add = (name: string) => {
          if (wanted.has(name)) return;
          wanted.add(name);
          const chunk = bundle[name];
          if (chunk?.type === "chunk") chunk.imports.forEach(add);
        };
        add(game.fileName);
        return [...wanted].map((name) => ({
          tag: "link",
          attrs: { rel: "prefetch", href: `/${name}`, as: "script", crossorigin: "" },
          injectTo: "head" as const,
        }));
      },
    },
  };
}

export default defineConfig(({ mode }) => ({
  plugins: [readyTheGame()],
  // The generated program client asks Node's way whether this is a production build.
  define: { "process.env.NODE_ENV": JSON.stringify(mode) },
  server: {
    // The maps are read from the program's own folder, one level up.
    fs: { allow: [".."] },
    // The payer service counts each visitor's allowance by the address the
    // proxy adds, as the reverse proxy in front of it does when hosted.
    proxy: { "/payer": { target: "http://127.0.0.1:8787", xfwd: true } },
  },
  preview: { headers: HEADERS },
  build: {
    target: "es2022",
    // Two pages: the project page at the address itself, and the game under /play.
    rolldownOptions: { input: ["index.html", "play/index.html"] },
  },
}));
