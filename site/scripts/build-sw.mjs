// Writes sw.js, the service worker, into the built site: node build-sw.mjs <folder>. It lists every file the game needs
// with a hash of it, so a visit is served whole from one build, and a new build downloads only the files that changed.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { PAGES } from "../src/pages.js";

const out = process.argv[2];
const files = readdirSync(out, { recursive: true, withFileTypes: true })
  .filter((f) => f.isFile())
  .map((f) => join(f.parentPath, f.name).slice(join(out, "/").length).replaceAll("\\", "/"))
  .filter((f) => /\.(js|css|wasm|woff2|webp|svg)$/.test(f) && f !== "sw.js")
  .concat("index.html")
  .sort();
const hash = (f) => createHash("sha256").update(readFileSync(join(out, f))).digest("hex");
const list = Object.fromEntries(files.map((f) => [f, hash(f)]));
const code = readFileSync(new URL("./sw.js", import.meta.url), "utf8");
writeFileSync(join(out, "sw.js"), `const FILES = ${JSON.stringify(list)};\nconst PAGES = ${JSON.stringify(PAGES)};\n${code}`);
console.log(`sw.js keeps ${files.length} files`);
