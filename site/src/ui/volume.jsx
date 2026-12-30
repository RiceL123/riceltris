import { onSettled } from "solid-js";
import { settings } from "../state.js";
import { VOLUME_STEP, noted, setSliding, sliding, volumeIcon, volumeText } from "../volume.js";
import { Icon } from "./widgets.jsx";

// How long the slider stays once the pointer has left, so it can be crossed to by a corner.
const LINGER_MS = 250;

/**
 * Mutes with a press, and has a slider under it while the pointer or the keys are on either. A finger has no hover:
 * its first tap opens the slider, and the next one mutes; a tap anywhere else closes it. The two are one thing to the
 * menu (data-group), which would else turn to the slider and move it from under the pointer.
 */
export function VolumeButton(props) {
  const { volume } = props.app;
  let root, button, track;
  let timer = 0;
  // What keeps it open: the mouse on it, a finger's tap, a drag, and the keys (keyed).
  let hovered = false;
  let tapped = false;
  let dragging = false;
  // Whether the press under way is a finger's on the button while the slider is closed.
  let opens = false;
  const show = () => {
    clearTimeout(timer);
    setSliding(true);
  };
  const keyed = () => root.contains(document.activeElement) && document.activeElement.matches(":focus-visible");
  const leave = () => {
    clearTimeout(timer);
    timer = setTimeout(() => { if (!(hovered || tapped || dragging || keyed())) setSliding(false); }, LINGER_MS);
  };
  const go = (el) => el.focus({ preventScroll: true });
  // By the track as it is drawn, turned with the menu: it is narrow and turned only a little, so its box is its line.
  const at = (e) => {
    const { bottom, height } = track.getBoundingClientRect();
    volume.set(Math.max(0, Math.min(100, Math.round(((bottom - e.clientY) / height) * (100 / VOLUME_STEP)) * VOLUME_STEP)));
  };
  // The slider's own keys, and the controller's, which come as the same events (app.padNav). Sideways goes on along the row.
  const keydown = (e) => {
    const d = { ArrowUp: 1, ArrowDown: -1, PageUp: 4, PageDown: -4 }[e.code];
    if (d) volume.step(d);
    else if (e.code === "Home" || e.code === "End") volume.set(e.code === "Home" ? 0 : 100);
    else if (["Enter", "NumpadEnter", "Space"].includes(e.code)) { if (!e.repeat) volume.toggle(); }
    else if (e.code === "Escape") go(button);
    else if (e.code === "ArrowLeft" || e.code === "ArrowRight") {
      go(button);
      props.app.consoleApi?.move([e.code === "ArrowLeft" ? -1 : 1, 0]);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  onSettled(() => {
    const down = (e) => {
      if (!sliding() || root.contains(e.target)) return;
      tapped = false;
      setSliding(false);
    };
    const up = () => {
      if (!dragging) return;
      dragging = false;
      leave();
    };
    addEventListener("pointerdown", down, true);
    for (const type of ["pointerup", "pointercancel"]) addEventListener(type, up, true);
    return () => {
      removeEventListener("pointerdown", down, true);
      for (const type of ["pointerup", "pointercancel"]) removeEventListener(type, up, true);
      clearTimeout(timer);
      setSliding(false);
    };
  });
  return (
    <div
      class="vol" data-volume="" data-group="" ref={root}
      onPointerEnter={(e) => { if (e.pointerType === "mouse") { hovered = true; show(); } }}
      onPointerLeave={() => { hovered = false; leave(); }}
      onFocusIn={() => keyed() && show()}
      onFocusOut={(e) => !root.contains(e.relatedTarget) && leave()}
    >
      <button
        ref={button} aria-label={settings.volume > 0 ? "Mute" : "Unmute"}
        onPointerDown={(e) => { opens = e.pointerType !== "mouse" && !sliding(); }}
        onClick={(e) => {
          if (opens && e.detail) {
            tapped = true;
            show();
          } else volume.toggle();
          opens = false;
        }}
      >
        <Icon name={volumeIcon()} />
      </button>
      <div class="vol-slide" hidden={!sliding()}>
        <span>
          <div
            class="grip" role="slider" tabindex="0" data-keys=""
            aria-label="Volume" aria-orientation="vertical" aria-valuemin="0" aria-valuemax="100" aria-valuenow={settings.volume} aria-valuetext={volumeText()}
            onPointerDown={(e) => {
              if (e.button !== 0) return;
              dragging = true;
              e.currentTarget.setPointerCapture(e.pointerId);
              at(e);
            }}
            onPointerMove={(e) => dragging && at(e)}
            onKeyDown={keydown}
          >
            <i ref={track} style={{ "--v": `${settings.volume}%` }} />
          </div>
          <b aria-hidden="true">{settings.volume}</b>
        </span>
      </div>
    </div>
  );
}

/** The volume for a moment as Alt and the wheel change it, where the slider isn't open. */
export function VolumeNote() {
  return (
    <div id="volume-note" role="status" hidden={!noted() || sliding()} style={{ "--v": `${settings.volume}%` }}>
      <Icon name={volumeIcon()} />
      <i />
      <span aria-label={`Volume: ${volumeText()}`}>{settings.volume}</span>
    </div>
  );
}
