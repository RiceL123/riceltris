import { defineConfig } from "vite";
import solid from "@solidjs/vite-plugin";
import { createReadStream, existsSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

const built = fileURLToPath(new URL("../target/site/", import.meta.url));
const runtime = /^\/(?:[^?#]*\/)?(pkg\/[^?#/]+|cold_clear\.(?:js|wasm)|cc-worker\.js|rtc\.js)(?:[?#]|$)/;
const types = { js: "text/javascript", wasm: "application/wasm" };

function runtimeAssets() {
  return {
    name: "riceltris-runtime-assets",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const m = runtime.exec(req.url || "");
        const file = m && built + m[1];
        if (!file || !existsSync(file)) return next();
        res.setHeader("Content-Type", types[file.split(".").pop()] || "application/octet-stream");
        res.setHeader("Content-Length", statSync(file).size);
        createReadStream(file).pipe(res);
      });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [solid(), runtimeAssets()],
  build: { outDir: "dist", assetsDir: "assets" },
});
