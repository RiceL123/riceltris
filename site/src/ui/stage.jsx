import { createEffect, createMemo, For, Show } from "solid-js";
import { ACTION_COLORS } from "../game.js";
import { drawBlock } from "../blocks.js";
import { TOUCH_LAYOUT } from "../app.js";
import { route } from "../router.js";
import { DRAWER_TABS } from "../modes.js";
import { playing, drawerOpen, touchOn, touchHint, brush, setBrush, painting, setPainting, hud, held, settings, skin, pads } from "../state.js";
import { GESTURES } from "../gestures.js";
import { Pane } from "./pages.jsx";
import { Chord } from "./widgets.jsx";
import { RoomRules } from "./lan.jsx";

const BRUSHES = [[8, "Garbage (8)"], [1, "I (1)"], [2, "J (2)"], [3, "L (3)"], [4, "O (4)"], [5, "S (5)"], [6, "T (6)"], [7, "Z (7)"], [0, "Erase (0 or right-click)"]];

function Brush() {
  const canvases = [];
  createEffect(() => skin(), (sk) => {
    if (!sk.colors.length) return;
    BRUSHES.forEach(([k], i) => {
      const c = canvases[i];
      const ctx = c.getContext("2d");
      ctx.clearRect(0, 0, c.width, c.height);
      if (k) drawBlock(ctx, 4, 4, 32, 32, k, sk);
      else {
        ctx.strokeStyle = "#8b8e96";
        ctx.lineWidth = 3;
        ctx.strokeRect(6, 6, 28, 28);
        ctx.beginPath();
        ctx.moveTo(10, 10); ctx.lineTo(30, 30); ctx.moveTo(30, 10); ctx.lineTo(10, 30);
        ctx.stroke();
      }
    });
  });
  return (
    <div id="brush" hidden={!hud.paint || (touchOn() && !painting())}>
      <For each={BRUSHES}>
        {([k, label], i) => (
          <button title={label} data-k={k} class={{ on: brush() === k }} onClick={() => setBrush(k)}>
            <canvas width="40" height="40" ref={(el) => (canvases[i()] = el)} />
          </button>
        )}
      </For>
    </div>
  );
}

function Drawer(props) {
  const app = props.app;
  const net = app.net;
  const tabs = () => (net.ui.room && (net.infoNow()?.host || net.infoNow()?.welcomed) ? [...DRAWER_TABS, ["Room", "room"]] : DRAWER_TABS);
  const tab = () => {
    const id = route().query.drawer;
    return tabs().some((t) => t[1] === id) ? id : tabs()[0][1];
  };
  return (
    <aside id="drawer" hidden={!drawerOpen()}>
      <Show when={drawerOpen()}>
        <div class="dhead">
          <b>Settings</b>
          <span class="live">{net.ui.room ? "LIVE · GAME RUNNING" : "GAME PAUSED"}</span>
          <button class="chip-btn" onClick={() => app.closeDrawer()}><span>Close</span><Chord id="settings" /></button>
        </div>
        <div class="tabs">
          <For each={tabs()}>
            {([label, id]) => <button class={{ on: tab() === id }} onClick={() => app.openDrawer(id)}>{label}</button>}
          </For>
        </div>
        <Show when={tab() === "room"} fallback={<Pane app={app} tab={tab()} compact />}>
          <RoomRules app={app} />
        </Show>
      </Show>
    </aside>
  );
}

function Chat(props) {
  const net = props.app.net;
  return (
    <div id="chat">
      <div class="log">
        <For each={net.ui.chat.slice(-6)}>
          {(l) => <div class={{ sys: l.from === null || l.from === undefined }}>{l.name ? `${l.name}: ${l.text}` : l.text}</div>}
        </For>
      </div>
      <input type="text" maxlength="200" placeholder="say something, Enter to send" hidden={!net.ui.typing}
        ref={(el) => (net.chatInput = el)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") net.closeChat(true);
          else if (e.key === "Escape") net.closeChat(false);
        }} />
    </div>
  );
}

export function Stage(props) {
  const app = props.app;
  // With no game, room or controller to follow, the page is left to rest.
  const busy = createMemo(() => playing() || app.net.ui.room || pads());
  createEffect(busy, (on) => (on ? app.run() : undefined));
  return (
    <div id="stage" hidden={!playing()} class={{ "drawer-open": drawerOpen(), touch: touchOn(), "touch-buttons": touchOn() && settings.touch === "buttons" }}>
      <canvas id="screen" />
      <div id="touch" hidden={!touchOn() || settings.touch !== "buttons"}>
        <For each={TOUCH_LAYOUT}>
          {([action, glyph]) => (
            <button class={{ held: !!held[action] }} style={{ color: ACTION_COLORS[action] }} ref={(el) => app.touchButtons.set(action, el)}>{glyph}</button>
          )}
        </For>
      </div>
      <div id="gesture-hint" hidden={!touchHint() || settings.touch === "buttons"} aria-hidden="true">
        <For each={GESTURES}>{([glyph, how, what]) => <p><i>{glyph}</i><span>{how}</span><b>{what}</b></p>}</For>
      </div>
      <div id="stage-bar">
        <button id="paint-button" hidden={!touchOn() || !hud.paint} class={{ "chip-btn": true, on: painting() }} onClick={() => setPainting(!painting())}><span>Paint</span></button>
        <button id="settings-button" class="chip-btn" title="Settings" onClick={() => app.toggleDrawer()}><span>Settings</span><Chord id="settings" /></button>
        <button id="menu-button" class="chip-btn" title="Menu (Esc)" onClick={() => app.openMenu()}><span>Menu</span><kbd>Esc</kbd></button>
      </div>
      <Brush />
      <div id="finish" hidden={!hud.finish}>
        <button id="watch-button" class="chip-btn" onClick={() => app.watchLast()}><span>Watch replay</span><kbd>W</kbd></button>
        <button id="retry-button" class="chip-btn" onClick={() => app.retry()}><span>Retry</span><kbd>R</kbd></button>
      </div>
      <div id="vod" hidden={!(hud.replay || hud.practice)}>
        <span class="how" hidden={!hud.replay || !touchOn() || settings.touch === "buttons"}>Tap to pause · swipe ← → 5 s<br />swipe ↑ ↓ for speed</span>
        <button id="practice-button" class="chip-btn" hidden={!hud.replay} onClick={() => app.practice()}><span>Practice from here</span><kbd>Z</kbd></button>
        <button id="back-button" class="chip-btn" hidden={!hud.practice} onClick={() => app.backToReplay()}><span>Back to replay</span><kbd>Esc</kbd></button>
      </div>
      <Drawer app={app} />
      <Show when={app.net.ui.overlay}>
        <Chat app={app} />
      </Show>
    </div>
  );
}

