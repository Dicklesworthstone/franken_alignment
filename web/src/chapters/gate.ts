import { approved, changedTo, LEAKS, NODES, ROUTES, SITES } from "../cases";
import { icon } from "../icons";
import { escape } from "../layout";
import { button, figure, notes, verdict, type Chapter } from "../parts";

/* ---------- An approval, and what is sent ---------- */
const rows: [edit: string, label: string, before: string, after: string][] = [
  ["payload", "What", approved.payload, changedTo.payload],
  ["target", "Where", approved.target, changedTo.target],
  ["units", "Budget", `${approved.units} units`, `${changedTo.units} units`],
  ["principal", "Who", approved.principal, changedTo.principal],
  ["revoked", "Approval", "in force", "withdrawn"],
];
const slips = `<div class="slips"><div class="slip"><p class="micro">You approved</p><dl>${rows.map(([, l, b]) => `<div><dt>${l}</dt><dd>${escape(b)}</dd></div>`).join("")}</dl></div><div class="slip sent"><p class="micro">The agent sends</p><div class="rows">${rows
  .map(([id, l, b, a]) => `<button type="button" aria-pressed="false" data-edit="${id}" data-before="${escape(b)}" data-after="${escape(a)}"><span>${l}</span><code>${escape(b)}</code><i>${icon("pen")}</i></button>`)
  .join("")}</div></div></div>${verdict()}<p class="again"><span>Send the same approval again:</span> <b data-again></b></p>`;

/* ---------- Every way out ---------- */
type Point = [x: number, y: number];
const PLACE: Point[] = [[74, 205], [262, 112], [262, 298], [462, 372], [462, 40], [652, 112], [652, 298], [846, 112], [846, 298]];
/** On a phone the map runs from top to bottom. */
const TALL: Point[] = [[205, 40], [106, 158], [304, 158], [362, 292], [48, 292], [106, 424], [304, 424], [106, 556], [304, 556]];
const wraps: Record<string, [wide: Point, tall: Point]> = {
  "2-7": [[560, 250], [215, 330]],
  "3-8": [[720, 408], [404, 470]],
  "4-7": [[690, 14], [6, 470]],
};
function map(tall: boolean) {
  const at = tall ? TALL : PLACE;
  const edge = ([a, b]: [number, number], leak = false) => {
    const [[x, y], [u, v]] = [at[a]!, at[b]!];
    const bend = wraps[`${a}-${b}`]?.[tall ? 1 : 0];
    const d = bend ? `M${x} ${y}Q${bend[0]} ${bend[1]} ${u} ${v}` : `M${x} ${y}L${u} ${v}`;
    return `<path class="way${leak ? " leak" : ""}" data-way="${a}-${b}" d="${d}"/>`;
  };
  const node = (name: string, i: number) => {
    const [x, y] = at[i]!;
    const kind = i === 0 ? "from" : i > 6 ? "to" : SITES.some(([s]) => s === i) ? "site" : "plain";
    const [w, h] = tall ? [128, 42] : [132, 44];
    const lines = name.split(" ");
    return `<g class="place ${kind}" data-place="${i}" transform="translate(${x} ${y})"><rect x="${-w / 2}" y="${-h / 2}" width="${w}" height="${h}" rx="12"/><text text-anchor="middle" y="4.500">${escape(lines.join(" "))}</text></g>`;
  };
  return `<svg class="map ${tall ? "tall" : "wide"}" viewBox="${tall ? "0 0 410 596" : "0 0 920 412"}" aria-hidden="true">${ROUTES.map((e) => edge(e)).join("")}${LEAKS.map((e) => edge(e, true)).join("")}${NODES.map(node).join("")}</svg>`;
}
const leaks = ["A registry token sits in the shell", "The build script has open network", "The helper has its own token"];
const toggle = (attrs: string, label: string, small = "") => `<button type="button" class="tog" aria-pressed="false" ${attrs}><i aria-hidden="true"></i><span>${escape(label)}</span>${small ? `<small>${small}</small>` : ""}</button>`;
const routes = `<div class="routes"><div class="mapbox">${map(false)}${map(true)}</div><div class="switches"><fieldset><legend>Side doors that open by accident</legend>${leaks.map((l, i) => toggle(`data-leak="${i}"`, l)).join("")}</fieldset><fieldset><legend>Where a gate stands <small>reviews a day</small></legend>${SITES.map(([n, cost], i) => toggle(`data-site="${i}"`, NODES[n]!, String(cost))).join("")}</fieldset></div></div>${verdict(button("Use the cheapest set that closes everything", "data-cheapest", "shield"))}`;

export const gate: Chapter = {
  id: "gate",
  nav: "The gate",
  label: "The gate",
  hue: "#ffc861",
  art: "gate",
  title: "It approves *this exact action*.",
  thesis: "An approval names who is acting, what they send, where it goes and what it may cost. It works once, and only for exactly that. The agent can’t talk its way past, because nothing at the gate listens to arguments.",
  sections: [
    {
      id: "edit",
      eyebrow: "After the approval",
      title: "Change one thing and *it stops fitting*.",
      body: figure({ name: "edit", todo: "Change anything the agent sends", kind: "recorded", source: "Rights::dispatch", body: slips }),
    },
    {
      id: "routes",
      eyebrow: "The ways out",
      title: "A gate is worth something when *every route* goes through it.",
      kicker: "Real setups grow side doors. The reference crate checks the map of routes, names the one that gets past, and works out the cheapest set of gates that closes them all.",
      body:
        figure({ name: "routes", todo: "Open a side door, then find the gate that closes it", kind: "recorded", source: "CoverageProblem", body: routes, foot: "The map is one you declare, so a route you forgot to draw is a route it can’t check." }) +
        notes([
          ["terminal", "Fits in front of what you run", "The design wraps tool calls, so this part needs no access to the model’s weights or activations."],
          ["mute", "Nothing to talk to", "The agent gets no channel to plead its case, and prompt injection can’t give it one."],
          ["stop", "Fails closed", "If the evidence is missing or a reviewer is down, the gate holds. That costs you some uptime."],
        ]),
    },
  ],
};
