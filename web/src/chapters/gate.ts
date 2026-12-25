import { LEAKS, NODES, ROUTES, SITES } from "../cases";
import { escape } from "../layout";
import { button, figure, notes, seg, verdict, type Chapter } from "../parts";

type Point = [x: number, y: number];
const PLACE: Point[] = [[74, 205], [262, 112], [262, 298], [462, 372], [462, 40], [652, 112], [652, 298], [846, 112], [846, 298]];
/** On a phone the map runs from top to bottom. */
const TALL: Point[] = [[205, 40], [106, 158], [304, 158], [342, 292], [68, 292], [106, 424], [304, 424], [106, 556], [304, 556]];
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
    const [w, h] = tall ? [128, 44] : [138, 48];
    return `<g class="place ${kind}" data-place="${i}" data-x="${x}" data-y="${y}" transform="translate(${x} ${y})"><rect x="${-w / 2}" y="${-h / 2}" width="${w}" height="${h}" rx="13"/><text text-anchor="middle" y="4.800">${escape(name)}</text></g>`;
  };
  return `<svg class="map ${tall ? "tall" : "wide"}" viewBox="${tall ? "0 0 410 596" : "0 0 920 412"}" aria-hidden="true">${ROUTES.map((e) => edge(e)).join("")}${LEAKS.map((e) => edge(e, true)).join("")}<g data-own></g>${NODES.map(node).join("")}</svg>`;
}
const leaks = ["A registry token in the shell", "The build script is online", "The helper has its own token"];
const toggle = (attrs: string, label: string) => `<button type="button" class="tog" aria-pressed="false" ${attrs}><i aria-hidden="true"></i><span>${escape(label)}</span></button>`;
const site = ([n]: (typeof SITES)[number], i: number) =>
  `<div class="site">${toggle(`data-site="${i}"`, NODES[n]!)}<span class="step"><button type="button" data-less="${i}" aria-label="Fewer reviews at the ${NODES[n]!.toLowerCase()}">−</button><b data-traffic="${i}"></b><button type="button" data-more="${i}" aria-label="More reviews at the ${NODES[n]!.toLowerCase()}">+</button></span></div>`;
const routes = `<div class="map-bar">${seg("mode", "What a touch on the map does", [
  ["gate", "Place gates"],
  ["draw", "Draw a route"],
])}<p class="hint"><span class="h-gate">Touch a box to put a gate there</span><span class="h-draw">Touch two boxes to join them</span></p><ul class="tiles"><li class="t-open"><b data-n="open">0</b><span data-open>ways out open</span></li><li><b data-n="cost">0</b><span>reviews a day</span></li><li class="t-best"><b data-n="best">0</b><span>cheapest cover</span></li></ul></div>
<div class="routes"><div class="mapbox">${map(false)}${map(true)}</div><div class="switches"><fieldset><legend>Side doors</legend>${leaks.map((l, i) => toggle(`data-leak="${i}"`, l)).join("")}</fieldset><fieldset><legend>Gates <small>reviews a day</small></legend>${SITES.map(site).join("")}</fieldset></div></div>${verdict(button("Close it the cheapest way", "data-cheapest", "shield", "go") + button("Start over", "data-reset", "redo"))}`;

export const gate: Chapter = {
  id: "gate",
  nav: "The gate",
  label: "The gate",
  hue: "#ffc861",
  art: "gate",
  title: "Every way out goes *through it*.",
  thesis: "A gate is worth something when nothing goes around it. The engine walks the whole map, names the route that gets past, and works out the cheapest set of gates that closes them all.",
  sections: [
    {
      id: "routes",
      eyebrow: "The ways out",
      title: "Leave a door open. *It finds it*.",
      body:
        figure({ name: "routes", todo: "Open a side door or draw one of your own, then close it for the least money", kind: "live", source: "CoverageProblem::minimum_cost_cut", body: routes, foot: "The answer covers the map you give it. Draw every route you know of." }) +
        notes([
          ["terminal", "Works with the agent you have", "It wraps tool calls. A hosted model you can’t look into is fine."],
          ["mute", "Nobody home to persuade", "The gate has no input for arguments, so there is nothing to inject a prompt into."],
          ["stop", "Fails closed", "Missing evidence, a silent reviewer, a stale fact: each one holds the action."],
        ]),
    },
  ],
};
