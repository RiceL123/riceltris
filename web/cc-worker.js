importScripts("cold_clear.js");

let cc = null;
const pending = [];

function send(json) {
  const size = cc.lengthBytesUTF8(json) + 1;
  const ptr = cc._malloc(size);
  cc.stringToUTF8(json, ptr, size);
  cc._cc_send(ptr);
  cc._free(ptr);
  flush();
  wake();
}

function flush() {
  for (;;) {
    const ptr = cc._cc_poll();
    if (!ptr) break;
    postMessage(cc.UTF8ToString(ptr));
  }
}

// Searches until there is nothing left to search, which only another message can change.
const immediate = new MessageChannel();
immediate.port1.onmessage = loop;
let busy = false;
function wake() {
  if (busy) return;
  busy = true;
  immediate.port2.postMessage(0);
}
function loop() {
  busy = !!cc._cc_work(8);
  flush();
  if (busy) immediate.port2.postMessage(0);
}

onmessage = (e) => {
  if (cc) send(e.data);
  else pending.push(e.data);
};

createColdClear().then((module) => {
  cc = module;
  for (const json of pending) send(json);
  pending.length = 0;
});
