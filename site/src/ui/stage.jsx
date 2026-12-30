import { createEffect, createMemo, For, Show } from "solid-js";
import { ACTION_COLORS } from "../game.js";
import { TOUCH_LAYOUT } from "../app.js";
import { gameBehind, playing, resumable, touchOn, touchHint, painting, setPainting, hud, vod, held, settings, pads } from "../state.js";
import { GESTURES } from "../gestures.js";
import { Brushes } from "./painter.jsx";
import { Chord, Icon } from "./widgets.jsx";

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

// The groups of buttons under a replay: an icon, what it does, its key as shown and as aria-keyshortcuts has it, and what
// it runs. The speed goes between the two that change it.
const REPLAY_BUTTONS = [
  [
    ["restart", "Restart", "R", "R", (app) => app.replayControl("restart")],
    ["back5", "Back 5 s", "←", "ArrowLeft", (app) => app.replayControl("back")],
    ["pause", "Pause", "Space", "Space", (app) => app.replayControl("pause")],
    ["forward5", "Forward 5 s", "→", "ArrowRight", (app) => app.replayControl("forward")],
  ],
  [
    ["slower", "Slower", "↓", "ArrowDown", (app) => app.replayControl("slower")],
    ["faster", "Faster", "↑", "ArrowUp", (app) => app.replayControl("faster")],
  ],
  [
    ["controls", "Practice from here", "Z", "Z", (app) => app.practice()],
    ["exit", "Exit", "Esc", "Escape", (app) => app.exitReplay()],
  ],
];

/**
 * The buttons of a replay. The keys go on working whatever was clicked: a click leaves the focus where it was, and on a
 * button the focus was moved to, Space still pauses and Enter presses it.
 */
function ReplayBar(props) {
  const still = () => vod.paused || vod.finished;
  const button = ([id, name, key, keys, run]) => {
    const label = () => `${id !== "pause" || !still() ? name : vod.finished ? "Watch again" : "Play"} (${key})`;
    return (
      <button class={id} title={label()} aria-label={label()} aria-keyshortcuts={keys} onClick={() => run(props.app)}>
        <Icon name={id === "pause" && still() ? "play" : id} />
      </button>
    );
  };
  return (
    <div id="replay-bar" role="toolbar" aria-label="Replay" hidden={!hud.replay} onMouseDown={(e) => e.preventDefault()} onKeyUp={(e) => e.code === "Space" && e.preventDefault()}>
      <span>{REPLAY_BUTTONS[0].map(button)}</span>
      <span>
        {button(REPLAY_BUTTONS[1][0])}
        <output aria-label="Speed">{`${vod.speed}×`}</output>
        {button(REPLAY_BUTTONS[1][1])}
      </span>
      <span>{REPLAY_BUTTONS[2].map(button)}</span>
    </div>
  );
}

export function Stage(props) {
  const app = props.app;
  // With no game, room or controller to follow, the page is left to rest. A game behind the menu is followed: one against
  // the clock goes on there (app.runsBehind).
  const busy = createMemo(() => playing() || !!resumable() || app.net.ui.room || pads());
  createEffect(busy, (on) => (on ? app.run() : undefined));
  return (
    <div id="stage" hidden={!playing() && !gameBehind()} inert={!playing()} class={{ touch: touchOn(), "touch-buttons": touchOn() && settings.touch === "buttons" }}>
      <canvas id="screen" />
      <div id="touch" hidden={!touchOn() || settings.touch !== "buttons"}>
        <For each={TOUCH_LAYOUT}>
          {([action, glyph]) => (
            <button class={{ held: !!held[action], gone: action === "hold" && !hud.hold }} style={{ color: ACTION_COLORS[action] }} ref={(el) => app.touchButtons.set(action, el)}>{glyph}</button>
          )}
        </For>
      </div>
      <div id="gesture-hint" hidden={!touchHint() || settings.touch === "buttons"} aria-hidden="true">
        <For each={GESTURES.filter(([, , what]) => hud.hold || what !== "hold")}>{([glyph, how, what]) => <p><i>{glyph}</i><span>{how}</span><b>{what}</b></p>}</For>
      </div>
      <div id="stage-bar">
        <button id="paint-button" hidden={!touchOn() || !hud.paint} class={{ "chip-btn": true, on: painting() }} onClick={() => setPainting(!painting())}><span>Paint</span></button>
        <button id="settings-button" class="chip-btn" title="Settings" onClick={() => app.openSettings()}><span>Settings</span><Chord id="settings" /></button>
        <button id="menu-button" class="chip-btn" title="Menu (Esc)" onClick={() => app.openMenu()}><span>Menu</span><kbd>Esc</kbd></button>
      </div>
      <div id="brush" class="brushes" hidden={!hud.paint || (touchOn() && !painting())}><Brushes /></div>
      <div id="finish" hidden={!hud.finish}>
        <button id="watch-button" class="chip-btn" onClick={() => app.watchLast()}><span>Watch replay</span><kbd>W</kbd></button>
        <button id="retry-button" class="chip-btn" onClick={() => app.retry()}><span>Retry</span><kbd>R</kbd></button>
      </div>
      <ReplayBar app={app} />
      <div id="vod" hidden={!hud.practice}>
        <button id="back-button" class="chip-btn" onClick={() => app.backToReplay()}><span>Back to replay</span><kbd>Esc</kbd></button>
      </div>
      <Show when={app.net.ui.overlay}>
        <Chat app={app} />
      </Show>
    </div>
  );
}

