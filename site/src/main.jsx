import { render } from "@solidjs/web";
import { App } from "./app.js";
import { Root } from "./ui/root.jsx";

async function main() {
  const wasm = await import(/* @vite-ignore */ new URL("pkg/riceltris_web.js", document.baseURI).href);
  await wasm.default();
  const app = new App(wasm);
  window.riceltris = app;
  await app.loadSkin();
  render(() => <Root app={app} />, document.body);
  app.attach(document.getElementById("stage"), document.getElementById("screen"));
  await app.boot();
}

main();
