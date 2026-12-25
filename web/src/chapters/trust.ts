import { icon, type Icon } from "../icons";
import { escape } from "../layout";
import { figure, notes, type Chapter } from "../parts";

/** The four grades of plan section 8.10. `asks` is how much of its work is looked at before it goes out, for the drawing. */
const grades: [name: string, line: string, glyph: Icon, asks: number][] = [
  ["Propose", "Everything it does is reviewed.", "eye", 1],
  ["Reviewed", "Exact rules, and a quick look by a small helper.", "people", 0.7],
  ["Sampled", "Exact rules, and audits it can’t predict.", "dice", 0.34],
  ["Bounded", "Exact rules, up to a fixed ceiling.", "shield", 0.12],
];
const DOTS = 40;
const stairs = `<ol class="stairs">${grades
  .map(([name, line, g, asks], i) => `<li style="--n:${i}"><div class="stair"><b>${i}</b>${icon(g)}<div class="grain" aria-hidden="true">${Array.from({ length: DOTS }, (_, k) => `<i${(k * 17) % DOTS < asks * DOTS ? ' class="on"' : ""}></i>`).join("")}</div></div><h4>${name}</h4><p>${escape(line)}</p></li>`)
  .join("")}</ol><ul class="moves"><li class="up">${icon("up")}<div><b>Up, slowly</b><span>A signed report on its record, time served at this grade, and a person’s decision.</span></div></li><li class="dn">${icon("bolt")}<div><b>Down, at once</b><span>A confirmed violation, a gap in the evidence, or a model that isn’t the one you knew.</span></div></li><li class="rs">${icon("redo")}<div><b>New weights, new start</b><span>A model update puts it back at the first step.</span></div></li></ul>`;

const loop: [glyph: Icon, name: string, line: string][] = [
  ["bug", "Something slips through", "Everything around it is frozen."],
  ["undo", "It is replayed", "In copies that hold no powers."],
  ["search", "The cause is found", "Down to the word where it turned."],
  ["check", "It becomes a test", "Every later version has to pass it."],
];
const cycle = `<ol class="cycle">${loop.map(([g, name, line]) => `<li>${icon(g)}<h4>${name}</h4><p>${line}</p></li>`).join("")}</ol>`;

const [ACROSS, DOWN] = [20, 9];
/** Agents that are late to confirm the stop. */
const LATE = new Set([47, 118, 133]);
const fleet = `<div class="fleet" role="img" aria-label="A stop spreading through 180 agents. 177 have confirmed it and 3 are listed as still open.">${Array.from({ length: ACROSS * DOWN }, (_, k) => {
  const far = Math.hypot((k % ACROSS) - 3, (Math.floor(k / ACROSS) - 4) * 1.15);
  return `<i${LATE.has(k) ? ' class="late"' : ""} style="--d:${Math.round(far * 90)}ms"></i>`;
}).join("")}</div><ul class="tiles"><li><b>${ACROSS * DOWN - LATE.size}</b><span>confirmed the stop</span></li><li class="t-open"><b>${LATE.size}</b><span>not yet, by name</span></li><li><b>0</b><span>assumed</span></li></ul>`;

export const trust: Chapter = {
  id: "trust",
  nav: "Trust",
  label: "Trust, over time",
  hue: "#ffa57c",
  art: "trust",
  title: "Let it *earn a longer leash*.",
  thesis: "You want agents that do more by themselves every month. Here they get there on a record you keep, one kind of action at a time. Climbing takes evidence. Falling takes one bad day.",
  sections: [
    {
      id: "grades",
      eyebrow: "Four grades",
      title: "Slow to climb, *quick to fall*.",
      body: figure({ name: "stairs", still: true, todo: "How much of an agent’s work is looked at before it goes out", kind: "design", source: "plan, section 8.10", body: stairs }),
    },
    {
      id: "learn",
      eyebrow: "When something goes wrong",
      title: "Every incident *makes the next one harder*.",
      body:
        `<div class="duo">${figure({ name: "cycle", still: true, todo: "One mistake, put to work", kind: "design", source: "plan, B7", body: cycle })}${figure({ name: "fleet", still: true, todo: "Stop the whole fleet, and know who heard", kind: "design", source: "plan, section 8.11", body: fleet })}</div>` +
        notes([
          ["dice", "Live traps", "Bait tasks run inside real work, with no way out to the world, so you know this week’s escape rate."],
          ["scale", "A budget for false alarms", "Needless stops are counted and costed. Going over budget opens an inquiry and never loosens a rule."],
          ["people", "Watchers are graded too", "By what they catch, what they miss, and how early they speak up."],
        ]),
    },
  ],
};
