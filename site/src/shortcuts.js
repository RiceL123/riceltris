const MODIFIERS = /^(Control|Shift|Alt|Meta)(Left|Right)$|^AltGraph$/;
const MAC = /Mac|iPhone|iPad/.test(navigator.platform);

// A shortcut is stored as "Mod+Shift+KeyK": Mod is Ctrl or Cmd, whichever was pressed, and the key is where
// it sits on the keyboard, as for the game keys. A modifier on its own is not a shortcut.
export function chordOf(e) {
  if (!e.code || MODIFIERS.test(e.code)) return null;
  return `${e.ctrlKey || e.metaKey ? "Mod+" : ""}${e.altKey ? "Alt+" : ""}${e.shiftKey ? "Shift+" : ""}${e.code}`;
}

export function chordParts(chord, keyLabel) {
  if (!chord) return [];
  const parts = chord.split("+");
  return parts.map((p, i) => (i === parts.length - 1 ? keyLabel(p) : p === "Mod" ? (MAC ? "⌘" : "Ctrl") : p));
}
