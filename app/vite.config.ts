import { defineConfig } from "vite";

export default defineConfig(({ mode }) => ({
  // The generated program client asks Node's way whether this is a production build.
  define: { "process.env.NODE_ENV": JSON.stringify(mode) },
  server: {
    // The maps are read from the program's own folder, one level up.
    fs: { allow: [".."] },
    proxy: { "/payer": "http://127.0.0.1:8787" },
  },
  build: {
    target: "es2022",
    // Two pages: the project page at the address itself, and the game under /play.
    rolldownOptions: { input: ["index.html", "play/index.html"] },
  },
}));
