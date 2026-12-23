// The service worker. build-sw.mjs puts FILES (path: sha-256) and PAGES over this.
const CACHE = "riceltris";
const root = new URL("./", self.location).href;
const keyOf = (path) => `${root}${path}?sha256=${FILES[path]}`;
// A theme's files are kept only once that theme has been used.
const optional = (path) => path.startsWith("themes/");

async function hashOf(bytes) {
  return [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))].map((b) => b.toString(16).padStart(2, "0")).join("");
}

// Fetches a file and keeps it if it is this build's. The browser's own cache is asked first, as the page has just
// loaded most of these; it can still hold the last build's, and then the network is asked.
async function keep(cache, path, modes) {
  for (const mode of modes) {
    const r = await fetch(root + path, { cache: mode, mode: "same-origin" }).catch(() => null);
    if (!r?.ok) continue;
    const bytes = await r.arrayBuffer();
    if (await hashOf(bytes) !== FILES[path]) continue;
    const kept = new Response(bytes, { headers: { "Content-Type": r.headers.get("Content-Type") } });
    await cache.put(keyOf(path), kept.clone());
    return kept;
  }
  return null;
}

self.addEventListener("install", (e) => e.waitUntil((async () => {
  const cache = await caches.open(CACHE);
  for (const path of Object.keys(FILES)) {
    if (await cache.match(keyOf(path))) continue;
    const got = await keep(cache, path, optional(path) ? ["only-if-cached"] : ["default", "reload"]);
    // Tried again on a later visit, with what has been kept so far.
    if (!got && !optional(path)) throw new Error(`can't keep ${path}`);
  }
})()));

self.addEventListener("activate", (e) => e.waitUntil((async () => {
  const cache = await caches.open(CACHE);
  const wanted = new Set(Object.keys(FILES).map(keyOf));
  for (const r of await cache.keys()) if (!wanted.has(r.url)) await cache.delete(r);
})()));

self.addEventListener("message", (e) => { if (e.data === "take over") self.skipWaiting(); });

async function page(request) {
  // A new build waits until no page uses the old one. With this the only page, that is now: hand over and load again.
  const { waiting } = self.registration;
  if (waiting && (await clients.matchAll()).length < 2) {
    waiting.postMessage("take over");
    return new Response("", { headers: { Refresh: "0" } });
  }
  return file("index.html", request);
}

async function file(path, request) {
  const cache = await caches.open(CACHE);
  return (await cache.match(keyOf(path))) || (optional(path) && (await keep(cache, path, ["default", "reload"]))) || fetch(request);
}

self.addEventListener("fetch", (e) => {
  const { request } = e;
  const url = request.url.replace(/[?#].*/, "");
  if (request.method !== "GET" || !url.startsWith(root)) return;
  const path = url.slice(root.length);
  if (request.mode === "navigate") {
    if (path === "" || PAGES.includes(path.replace(/\/$/, ""))) e.respondWith(page(request));
  } else if (Object.hasOwn(FILES, path)) e.respondWith(file(path, request));
});
