import { render } from "@solidjs/web";
import { App } from "./app.js";
import { Root } from "./ui/root.jsx";
import { initTheme } from "./themes.js";
import { setAccent } from "./accent.js";
import { settings } from "./state.js";
import { isScuffed, setScuffed } from "./scuffed.js";

// The base stylesheet, which index.html loads without holding up the page.
function styled() {
  const link = document.getElementById("base-css");
  if (link.sheet && link.media === "all") return null;
  return new Promise((done) => {
    link.addEventListener("load", done, { once: true });
    link.addEventListener("error", done, { once: true });
  });
}

async function main() {
  const base = styled();
  setAccent(settings.accent);
  setScuffed(isScuffed());
  const themed = initTheme(settings.theme);
  const wasm = await import(/* @vite-ignore */ new URL("pkg/riceltris_web.js", document.baseURI).href);
  const exports = await wasm.default();
  const app = new App(wasm);
  app.memory = exports.memory;
  window.riceltris = app;
  await app.loadSkin();
  await themed;
  await base;
  render(() => <Root app={app} />, document.body);
  app.attach(document.getElementById("stage"), document.getElementById("screen"));
  document.getElementById("boot").remove();
  await app.boot();
  // Keeps the site for the next visit, which then needs no network (scripts/build-sw.mjs).
  if (import.meta.env.PROD) navigator.serviceWorker?.register("sw.js").catch((e) => console.warn("not kept for offline", e));
}

main();
