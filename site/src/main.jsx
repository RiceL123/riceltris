import { render } from "@solidjs/web";
import { App } from "./app.js";
import { Root } from "./ui/root.jsx";
import { initTheme } from "./themes.js";
import { setAccent } from "./accent.js";
import { settings } from "./state.js";
import { isScuffed, setScuffed } from "./scuffed.js";

async function main() {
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
  render(() => <Root app={app} />, document.body);
  app.attach(document.getElementById("stage"), document.getElementById("screen"));
  await app.boot();
}

main();
