import { ACTION_ORDER, SHORTCUT_ORDER } from "./store.js";
import { setCapturing } from "./state.js";

const MOST = 4;

// Waits for a key ("key"), a controller button ("pad") or keys pressed together ("chord") and gives it to `id`,
// an action or a shortcut. Esc leaves everything as it was.
export function capture(app, kind, id) {
  app.input.capture?.done(null);
  setCapturing({ kind, action: id });
  app.input.capture = {
    kind,
    done: (name) => {
      app.input.capture = null;
      setCapturing(null);
      if (!name) return;
      app.update((s) => {
        // A key does one thing: whatever had it before gives it up.
        for (const k of SHORTCUT_ORDER) if (s.shortcuts[k] === name) s.shortcuts[k] = "";
        if (kind === "chord") {
          for (const list of Object.values(s.keys)) if (list.includes(name)) list.splice(list.indexOf(name), 1);
          s.shortcuts[id] = name;
          return;
        }
        const map = kind === "key" ? s.keys : s.pad;
        for (const other of ACTION_ORDER) {
          const list = map[other];
          for (let i = list.length - 1; i >= 0; i--) if (list[i] === name) list.splice(i, 1);
        }
        map[id].push(name);
        while (map[id].length > MOST) map[id].shift();
      });
    },
  };
}
