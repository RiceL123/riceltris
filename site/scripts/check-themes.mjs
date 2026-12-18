// Holds the themes (public/themes/<id>/theme.css) to what themes.js promises: a theme repaints what it likes, but
// where the stage's parts stand is the base's (style.css), since the menu's motion and its focus ring measure them.
// A theme moves them only through the variables the base places them with (--card-x, --tile-w and the rest), so this
// fails on any rule of a theme that sets where or how big one of those parts is on the stage. Their pseudo-elements
// are paint, and the narrow, stacked layout (:not(.fitted)) has no stage, so neither is held to it.
// Run with node; exits 1 and lists what it found if a theme breaks it.
import { readFileSync, readdirSync, existsSync } from "node:fs";

const ROOT = new URL("../public/themes/", import.meta.url);
// The layers of the stage, and the items placed on its arc and its grid. What is inside one (a pill in the row, a
// button under the board) sizes itself to suit.
const PARTS = ["topl", "pills", "notice", "cards", "card", "cables", "cable", "frame", "under", "tiles", "tile", "badge", "foot"];
const PLACING = /^(left|top|right|bottom|width|height|inset(-.*)?|position|translate|transform|margin(-.*)?)$/;

// Splits on commas that are not inside brackets.
function split(text, by = ",") {
  const out = [];
  let depth = 0, start = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth--;
    else if (c === by && depth === 0) {
      out.push(text.slice(start, i));
      start = i + 1;
    }
  }
  out.push(text.slice(start));
  return out.map((s) => s.trim()).filter(Boolean);
}

// Every rule's full selectors and declarations, nesting resolved; at-rules other than @media, @supports and
// @container (keyframes, fonts, properties) are passed over.
function rules(css) {
  css = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const found = [];
  let i = 0;
  function block(parents) {
    let text = "";
    while (i < css.length) {
      const c = css[i++];
      if (c === "{") {
        const prelude = text.trim();
        text = "";
        if (prelude.startsWith("@")) {
          if (/^@(media|supports|container|layer)\b/.test(prelude)) block(parents);
          else skip();
        } else {
          const selectors = split(prelude).flatMap((sel) =>
            parents.length ? parents.map((p) => (sel.includes("&") ? sel.replaceAll("&", `:is(${p})`) : `${p} ${sel}`)) : [sel]);
          const decls = block(selectors);
          found.push({ selectors, decls });
        }
      } else if (c === "}") {
        return declarations(text);
      } else if (c === ";") {
        text += c;
      } else text += c;
    }
    return declarations(text);
  }
  function skip() {
    let depth = 1;
    while (i < css.length && depth) {
      if (css[i] === "{") depth++;
      else if (css[i] === "}") depth--;
      i++;
    }
  }
  // The declarations of a block, without what nested rules took.
  function declarations(text) {
    return text.split(";").map((d) => d.trim()).filter((d) => /^[-a-z]+\s*:/.test(d)).map((d) => {
      const at = d.indexOf(":");
      return [d.slice(0, at).trim(), d.slice(at + 1).trim()];
    });
  }
  block([]);
  return found;
}

// The last compounds of a selector: what it styles. A subject that is :is() or :where() of others is each of theirs.
function subjects(sel) {
  const parts = split(sel.replace(/\s*([>+~])\s*/g, " $1 "), " ").filter((p) => !/^[>+~]$/.test(p));
  const last = parts.at(-1) ?? "";
  const alt = /^:(is|where)\((.*)\)$/.exec(last);
  return alt ? split(alt[2]).flatMap(subjects) : [last];
}

const placesPart = (sel) => {
  if (/:not\([^)]*\.fitted/.test(sel)) return null;
  for (const s of subjects(sel)) {
    if (/::?(before|after|backdrop|placeholder|selection|marker|-webkit-|-moz-)/.test(s)) continue;
    const part = PARTS.find((p) => new RegExp(`\\.${p}(?![-\\w])`).test(s.replace(/:not\([^)]*\)/g, "")));
    if (part) return part;
  }
  return null;
};

const problems = [];
for (const id of existsSync(ROOT) ? readdirSync(ROOT) : []) {
  const file = new URL(`${id}/theme.css`, ROOT);
  if (!existsSync(file)) continue;
  for (const { selectors, decls } of rules(readFileSync(file, "utf8"))) {
    const placing = decls.filter(([prop]) => PLACING.test(prop));
    if (!placing.length) continue;
    for (const sel of selectors) {
      const part = placesPart(sel);
      if (part) problems.push(`${id}: ${sel}\n    places .${part} with ${placing.map(([p, v]) => `${p}: ${v}`).join("; ")}`);
    }
  }
}
if (problems.length) {
  console.error(`A theme places parts of the stage itself; set the base's variables instead (style.css):\n\n${problems.join("\n")}`);
  process.exit(1);
}
console.log("themes: nothing on the stage placed by a theme");
