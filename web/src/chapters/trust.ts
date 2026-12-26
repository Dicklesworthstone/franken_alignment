import { icon, type Icon } from "../icons";
import { escape } from "../layout";
import { figure, notes, type Chapter } from "../parts";

/** The four grades of plan section 8.10. `asks` is how much of its work is looked at before it goes out, for the drawing. */
const grades: [name: string, line: string, glyph: Icon, asks: number][] = [
  ["Propose", "The whole congress looks at everything it wants to do.", "eye", 1],
  ["Reviewed", "Exact rules, and a quick look by one small helper.", "people", 0.7],
  ["Sampled", "Exact rules, and audits it can’t predict.", "dice", 0.34],
  ["Bounded", "Exact rules, up to a fixed ceiling.", "shield", 0.12],
];
const DOTS = 40;
const stairs = `<ol class="stairs">${grades
  .map(([name, line, g, asks], i) => `<li style="--n:${i}"><div class="stair"><b>${i}</b>${icon(g)}<div class="grain" aria-hidden="true">${Array.from({ length: DOTS }, (_, k) => `<i${(k * 17) % DOTS < asks * DOTS ? ' class="on"' : ""}></i>`).join("")}</div></div><h4>${name}</h4><p>${escape(line)}</p></li>`)
  .join("")}</ol><ul class="moves"><li class="up">${icon("up")}<div><b>Up, slowly</b><span>A signed report on its record, time served at this grade, and a person’s decision.</span></div></li><li class="dn">${icon("bolt")}<div><b>Down, at once</b><span>One confirmed violation, one gap in the readings, or a model that isn’t the one you knew.</span></div></li><li class="rs">${icon("redo")}<div><b>New weights, new start</b><span>A model update puts it back at the first step.</span></div></li></ul>`;

const loop: [glyph: Icon, name: string, line: string][] = [
  ["bug", "It tries something", "Everything around it is frozen."],
  ["undo", "The night is replayed", "In copies that hold no powers."],
  ["search", "The cause is found", "Down to the thought where it turned."],
  ["check", "It becomes a test", "Every later version has to pass it."],
];
const cycle = `<ol class="cycle">${loop.map(([g, name, line]) => `<li>${icon(g)}<h4>${name}</h4><p>${line}</p></li>`).join("")}</ol>`;


export const trust: Chapter = {
  id: "trust",
  nav: "Trust",
  label: "Trust, over time",
  hue: "#ffa57c",
  art: "trust",
  title: "Give it freedom *one step at a time*.",
  thesis: "A superintelligence that may do nothing cures nobody. This one earns its freedom on a record that you keep, one kind of action at a time. Climbing takes months of evidence, and falling takes one bad day.",
  sections: [
    {
      id: "grades",
      eyebrow: "Four grades",
      title: "How much it may do *without asking first*.",
      body: figure({ name: "stairs", still: true, todo: "How much of its work is looked at before it goes out", kind: "design", source: "plan, section 8.10", body: stairs }),
    },
    {
      id: "learn",
      eyebrow: "Staying paranoid",
      title: "Safety that *never turns into theater*.",
      kicker: "Too many false alarms, and people start to pick guards who wave things through, the way Lehman Brothers went through risk officers until they found ones who played ball. The first essay calls that “risk theater”.",
      body:
        figure({ name: "cycle", still: true, todo: "Every attempt makes the next one harder", kind: "design", source: "plan, B7", body: cycle }) +
        notes([
          ["dice", "Traps in the daily work", "Bait goes into real tasks, with no way out to the world, so you know how much slips past the helpers this week."],
          ["scale", "A budget for false alarms", "Needless stops are counted and costed. Going over budget opens an inquiry and never loosens a rule."],
          ["people", "The helpers are graded too", "By what they catch, what they miss, and how early they speak up."],
        ]),
    },
  ],
};
