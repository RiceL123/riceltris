import { createSignal } from "solid-js";

export const PAGES = ["play", "settings", "replays", "lan", "scoring", "about"];
export const base = new URL(document.baseURI).pathname;

function clean(query) {
  return Object.fromEntries(Object.entries(query).filter(([, v]) => v !== undefined && v !== null && v !== "" && v !== false).map(([k, v]) => [k, v === true ? "" : String(v)]));
}

function read() {
  let path = location.pathname.startsWith(base) ? location.pathname.slice(base.length) : "";
  path = path.replace(/^\/+|\/+$/g, "");
  const page = PAGES.includes(path) ? path : "";
  return { page, query: Object.fromEntries(new URLSearchParams(location.search)), known: page === path || path === "index.html" || path === "404.html" };
}

const [route, setRoute] = createSignal(read());
export { route };

export function href(page, query = {}) {
  const s = new URLSearchParams(clean(query)).toString().replace(/=(&|$)/g, "$1");
  return base + page + (s ? `?${s}` : "");
}

export function current() {
  return read();
}

export function go(page, query = {}, replace = false) {
  const url = href(page, query);
  if (url !== location.pathname + location.search) history[replace ? "replaceState" : "pushState"](null, "", url);
  setRoute({ page, query: clean(query), known: true });
}

export function patch(changes) {
  const r = read();
  go(r.page, { ...r.query, ...changes }, true);
}

export function onPop(fn) {
  addEventListener("popstate", () => {
    const r = read();
    setRoute(r);
    fn(r);
  });
}
