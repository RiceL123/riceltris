// Web Worker hosting Cold Clear 2 (cold_clear.js / cold_clear.wasm, built by
// scripts/build-web.sh). The game posts TBP JSON strings; replies are posted
// back as JSON strings. Between messages the worker keeps searching in short
// slices so new messages are picked up within a few milliseconds.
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
}

function flush() {
  for (;;) {
    const ptr = cc._cc_poll();
    if (!ptr) break;
    postMessage(cc.UTF8ToString(ptr));
  }
}

// Zero-delay rescheduling (setTimeout(0) is clamped to ~4 ms when nested).
const tick = new MessageChannel();
tick.port1.onmessage = loop;
function loop() {
  const busy = cc._cc_work(8);
  flush();
  if (busy) tick.port2.postMessage(0);
  else setTimeout(loop, 10);
}

onmessage = (e) => {
  if (cc) send(e.data);
  else pending.push(e.data);
};

createColdClear().then((module) => {
  cc = module;
  for (const json of pending) send(json);
  pending.length = 0;
  loop();
});
