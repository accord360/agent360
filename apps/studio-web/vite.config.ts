import { copyFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { defineConfig } from "vite";
import tailwindcss from "@tailwindcss/vite";
import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import react from "@vitejs/plugin-react";

// Keep the repository brand kit canonical. Only ship the artwork Studio uses.
const publicDir = fileURLToPath(new URL("./public/", import.meta.url));
mkdirSync(publicDir, { recursive: true });
for (const asset of [
  "Logos/color-horizontal.svg",
  "Logos/dark-background-horizontal.svg",
  "Logos/color-symbol.svg",
  "Web/site.webmanifest",
  "Web/maskable.png",
  ...[192, 512].map((size) => "Web/icon-" + size + ".png"),
  "Web/apple-touch-icon.png",
]) {
  copyFileSync(
    new URL("../../brand/agent360/" + asset, import.meta.url),
    publicDir + asset.split("/")[1],
  );
}
export default defineConfig({
  publicDir,
  server: {
    host: "127.0.0.1",
    port: 3612,
    proxy: {
      "/api/studio": "http://127.0.0.1:3613",
      "/auth/github": "http://127.0.0.1:3613",
    },
  },
  plugins: [
    tailwindcss(),
    tanstackStart({
      spa: { enabled: true, prerender: { outputPath: "/index.html" } },
    }),
    react(),
  ],
});
