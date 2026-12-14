// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / vite.config
//  One interface, three homes.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Relative paths, because the demo may live at username.github.io/bazus, the
// office page at a server's root, and the desktop app inside a program.
export default defineConfig(({ mode }) => ({
  base: "./",
  plugins: [react()],
  resolve: {
    // Each home gets only its own way of fetching data. The desktop program
    // does not carry the demo, and the demo does not carry the desktop code.
    alias: { "#source": `/src/api/${mode === "desktop" || mode === "office" ? mode : "demo"}.ts` },
  },
  server: { port: 5173, strictPort: true },
  build: {
    emptyOutDir: true,
    target: "es2022",
    // Small files would be pasted into the CSS, and the page's own security
    // policy refuses fonts that do not come from a file.
    assetsInlineLimit: 0,
  },
}));
