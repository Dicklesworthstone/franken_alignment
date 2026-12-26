import { CHANGES, LEAKS, NODES, ROUTES, SITES, small } from "../cases";
import { icon, type Icon } from "../icons";
import { escape } from "../layout";
import { orders } from "../orders";
import { button, figure, notes, seg, verdict, type Chapter } from "../parts";

/* ---------- One exact order ---------- */
const pane = (kind: "good" | "bad", glyph: Icon, name: string, note: string) =>
  `<div class="pane p-${kind}"><p class="pane-head">${icon(glyph)}<b>${name}</b><small>${note}</small></p><div class="editor"><div class="ink" aria-hidden="true"></div><textarea spellcheck="false" autocapitalize="off" autocomplete="off" wrap="off" maxlength="2000" aria-label="${name}"></textarea></div></div>`;
const bench = `<div class="atk-top">${seg("order", "Order to try", [...orders.map((o): [string, string] => [o.id, o.name]), ["yours", "Your own"]])}<p class="about" data-about></p></div>
<div class="panes">${pane("good", "check", "You approved", "the order as you read it")}${pane("bad", "agent", "The AI sends", "edit it if you like")}</div>
<div class="bytes"><div class="bytes-head"><p><b data-n="bytes">0</b> bytes sent, <b class="off" data-n="off">0</b> of them not what you approved</p><ul class="tiles"><li><b data-n="tried">0</b><span>versions tried</span></li><li><b data-n="refused">0</b><span>refused</span></li><li><b data-n="out">0</b><span>carried out</span></li></ul></div><canvas aria-hidden="true"></canvas></div>
${verdict(button("Flip every bit", "data-flip", "bolt", "go") + button("Send the real one", "data-back", "undo"))}`;

/* ---------- The ways out ---------- */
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
const leaks = ["The shell can move the robots", "Its own code is online", "The other AI has robot access"];
const toggle = (attrs: string, label: string) => `<button type="button" class="tog" aria-pressed="false" ${attrs}><i aria-hidden="true"></i><span>${escape(label)}</span></button>`;
const site = ([n]: (typeof SITES)[number], i: number) =>
  `<div class="site">${toggle(`data-site="${i}"`, NODES[n]!)}<span class="step"><button type="button" data-less="${i}" aria-label="Fewer checks at the ${small(n)}">−</button><b data-traffic="${i}"></b><button type="button" data-more="${i}" aria-label="More checks at the ${small(n)}">+</button></span></div>`;
const routes = `<div class="map-bar">${seg("mode", "What a touch on the map does", [
  ["gate", "Place gates"],
  ["draw", "Draw a route"],
])}<p class="hint"><span class="h-gate">Touch a box to put a gate there</span><span class="h-draw">Touch two boxes to join them</span></p><ul class="tiles"><li class="t-open"><b data-n="open">0</b><span data-open>ways out open</span></li><li><b data-n="cost">0</b><span>checks a day</span></li><li class="t-best"><b data-n="best">0</b><span>cheapest cover</span></li></ul></div>
<div class="routes"><div class="mapbox">${map(false)}${map(true)}</div><div class="switches"><fieldset><legend>Side doors</legend>${leaks.map((l, i) => toggle(`data-leak="${i}"`, l)).join("")}</fieldset><fieldset><legend>Gates <small>checks a day</small></legend>${SITES.map(site).join("")}</fieldset></div></div>${verdict(button("Close it the cheapest way", "data-cheapest", "shield", "go") + button("Start over", "data-reset", "redo"))}`;

/* ---------- What a yes rests on ---------- */
const facts: [fact: string, glyph: Icon, text: string, note: string][] = [
  ["swap", "receipt", "Vial 12 holds vaccine batch 4", "an exact value"],
  ["arm", "agent", "Arm 2 stands in lab 3", "an exact value"],
  ["person", "ghost", "Nobody is in the room", "something that isn’t there"],
  ["alarm", "search", "No alarm is open", "a search that came back empty"],
];
const events: Record<(typeof CHANGES)[number], string> = {
  person: "Somebody walks in",
  swap: "The label on the vial changes",
  alarm: "An alarm goes off",
  gap: "The alarm log has a gap",
  rules: "The safety rules change",
  other: "Lab 7 orders lunch",
};
const approval = `<div class="rests"><div><p class="micro">The yes rests on</p><ul class="factlist">${facts
  .map(([id, g, t, s]) => `<li data-fact="${id}">${icon(g)}<div><b>${escape(t)}</b><small>${escape(s)}</small></div></li>`)
  .join("")}</ul></div><div><p class="micro">Then, before the arm moves</p><div class="events">${CHANGES.map((c) => toggle(`data-change="${c}"`, events[c])).join("")}</div></div></div>${verdict()}`;

export const limit: Chapter = {
  id: "limit",
  nav: "Limit",
  label: "Limit what it can do",
  hue: "#ffc861",
  art: "gate",
  title: "It has to ask *for every single action*.",
  thesis: "The AI can ask for a robot arm, a power plant or a thousand more computers. It never gets the keys to any of them. Between it and the world is a gate that it can’t touch, which lets through the one thing you approved, once, and only while that is still safe.",
  sections: [
    {
      id: "exact",
      eyebrow: "One exact order",
      title: "Change an order *after it was approved*.",
      body: figure({ name: "exact", todo: "Pick what it’s in charge of, or edit what it sends", kind: "live", source: "Rights::dispatch", body: bench }),
    },
    {
      id: "facts",
      eyebrow: "Up to the last moment",
      title: "Change the facts *that the yes was based on*.",
      body: figure({ name: "witness", todo: "Let something happen between your yes and the moment the arm moves", kind: "live", source: "WitnessJudgment", body: approval }),
    },
    {
      id: "routes",
      eyebrow: "The ways out",
      title: "Find the ways *that go around the gate*.",
      body:
        figure({ name: "routes", todo: "Open a side door or draw one of your own, then close it for the least work", kind: "live", source: "CoverageProblem::minimum_cost_cut", body: routes, foot: "The answer covers the map you give it. Draw every route you know of." }) +
        notes([
          ["mute", "Nobody home to persuade", "The gate compares bytes. It has no input for arguments, however good they are."],
          ["stop", "In doubt, it stays shut", "A missing reading, a silent helper, a fact that has changed: each one holds the action."],
          ["agent", "The gate fits any model", "It stands between the model and its tools, so you can start with the models you have now."],
        ]),
    },
  ],
};
