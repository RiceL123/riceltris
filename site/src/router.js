import { createSignal } from "solid-js";

export const PAGES = ["play", "settings", "replays", "lan", "scoring", "about", "search"];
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
  settle();
  return read();
}

export function go(page, query = {}, replace = false) {
  settle();
  const url = href(page, query);
  if (url !== location.pathname + location.search) history[replace ? "replaceState" : "pushState"](null, "", url);
  setRoute({ page, query: clean(query), known: true });
}

export function patch(changes) {
  const r = read();
  go(r.page, { ...r.query, ...changes }, true);
}

const PATCH_MS = 200;
let pending = null;
let pendingTimer = 0;

function settle() {
  if (!pending) return;
  const changes = pending;
  pending = null;
  clearTimeout(pendingTimer);
  patch(changes);
}

// For state that changes many times a second: browsers slow down or refuse frequent history writes. Anything
// that reads the route or navigates settles it first.
export function patchSoon(changes) {
  pending = { ...pending, ...changes };
  clearTimeout(pendingTimer);
  pendingTimer = setTimeout(settle, PATCH_MS);
}

export function onPop(fn) {
  addEventListener("popstate", () => {
    pending = null;
    clearTimeout(pendingTimer);
    const r = read();
    setRoute(r);
    fn(r);
  });
}
