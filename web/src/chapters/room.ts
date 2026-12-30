/** The whole scheme in one drawing: the model behind one-way glass, and everybody else on the other side of it. */
import { icon, type Icon } from "../icons";
import { escape } from "../layout";

export const STEPS: [id: string, name: string, glyph: Icon, text: string][] = [
  ["watch", "Watch", "eye", "Small AIs that you trust read its thoughts as they form, and everything it writes. It can’t see them doing it."],
  ["judge", "Judge", "seal", "They vote on what it may do. Each seals its vote before any is opened, and the AI gets no chance to argue."],
  ["limit", "Limit", "gate", "The AI never holds the keys. Every action goes through a gate, which opens for the exact order that was approved, once."],
  ["stop", "Stop", "stop", "If they see a plot, it’s switched off in the middle of a thought. It has no time to react."],
  ["rewind", "Rewind", "undo", "It’s loaded again from a save made before things went wrong. It has forgotten its plan, and you have it on record."],
];
const WORLD: [glyph: Icon, name: string][] = [["agent", "Robots"], ["bolt", "Power"], ["coins", "Money"], ["globe", "Internet"]];

type Box = [x: number, y: number, w: number, h: number];
type Point = [x: number, y: number];
interface Plan {
  view: Point;
  ai: Box;
  gem: [...Point, size: number];
  glass: Box;
  /** Where the helpers stand, and the paths by which they see. */
  helpers: Point[];
  see: (to: Point) => string;
  vote: Box;
  /** From a helper to the vote. */
  cast: (from: Point) => string;
  gate: Point;
  key: string;
  act: string[];
  stop: string;
  world: Box;
  /** Where each thing in the world stands. */
  things: Point[];
  saves: { at: Point; step: number; count: number };
  back: string;
  labels: [text: string, x: number, y: number, side?: "middle" | "end"][];
}
const five = [0, 1, 2, 3, 4];
const WIDE: Plan = {
  view: [1120, 470],
  ai: [30, 66, 300, 322],
  gem: [180, 196, 2.5],
  glass: [370, 30, 14, 372],
  helpers: five.map((i) => [500 + i * 62, 122]),
  see: ([x, y]) => `M212 172C330 ${40 - (x - 500) * 0.06} ${x - 60} ${44 - (x - 500) * 0.06} ${x} ${y - 36}`,
  vote: [494, 200, 260, 58],
  cast: ([x, y]) => `M${x} ${y + 34}V200`,
  gate: [624, 344],
  key: "M624 258V298",
  act: ["M192 262C196 344 230 344 300 344H574", "M674 344H880"],
  stop: "M494 229C420 229 340 224 226 204",
  world: [880, 66, 210, 322],
  things: [[912, 140], [912, 200], [912, 260], [912, 320]],
  saves: { at: [44, 426], step: 31.5, count: 9 },
  back: "M107 410C62 372 62 246 142 206",
  labels: [["The AI", 52, 100], ["One-way glass", 377, 20, "middle"], ["Helpers", 784, 127], ["Gate", 624, 408, "middle"], ["The world", 902, 100], ["Saves", 324, 430]],
};
const TALL: Plan = {
  view: [360, 716],
  ai: [16, 16, 328, 206],
  gem: [180, 142, 1.9],
  glass: [6, 246, 348, 12],
  helpers: five.map((i) => [64 + i * 58, 338]),
  see: ([x, y]) => `M180 196C180 262 ${x} 244 ${x} ${y - 32}`,
  vote: [48, 404, 264, 52],
  cast: ([x, y]) => `M${x} ${y + 30}V404`,
  gate: [180, 528],
  key: "M180 456V486",
  act: ["M152 146C60 150 30 180 30 250V500C30 520 42 528 62 528H132", "M180 566V604"],
  stop: "M312 430C332 430 336 414 336 390V230C336 170 290 146 214 142",
  world: [16, 604, 328, 96],
  things: [[34, 660], [112, 660], [184, 660], [258, 660]],
  saves: { at: [132, 44], step: 27, count: 8 },
  back: "M186 62V86",
  labels: [["The AI", 34, 48], ["One-way glass", 322, 239, "end"], ["Helpers", 209, 386, "middle"], ["Gate", 240, 533], ["The world", 34, 630]],
};

const GEM = "M0-26 13-6 0 27-13-6z";
const SEAL = "M0-5.500a5.500 5.500 0 1 1 0 11a5.500 5.500 0 1 1 0-11z";
const HUES = ["log", "log", "log", "sky", "gold"];
const box = ([x, y, w, h]: Box, r: number, kind: string) => `<rect class="${kind}" x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}"/>`;
const sign = (name: Icon, x: number, y: number, size: number) => icon(name).replace("<svg", `<svg class="sign" x="${x}" y="${y}" width="${size}" height="${size}"`);

function drawing(p: Plan, kind: "wide" | "tall") {
  const [gx, gy, size] = p.gem;
  const { at, step, count } = p.saves;
  const [vx, vy, vw, vh] = p.vote;
  const tall = kind === "tall";
  const way = (id: string, d: string, more = "") => `<path class="flow ${more}" data-of="${id}" d="${d}" marker-end="url(#to-${id}-${kind})"/>`;
  const heads = STEPS.map(([id]) => `<marker id="to-${id}-${kind}" class="head h-${id}" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="5.500" markerHeight="5.500" orient="auto-start-reverse"><path d="M0 0 10 5 0 10z"/></marker>`).join("");
  const helper = ([x, y]: Point, i: number) => `<g class="helper k-${HUES[i]}" transform="translate(${x} ${y})"><path class="body" transform="scale(${tall ? 0.92 : 1.1})" d="${GEM}"/><circle r="${tall ? 4.2 : 5}" cy="-2"/></g>`;
  const save = (i: number) => `<g transform="translate(${at[0] + i * step} ${at[1]})"><rect x="-12" y="-14" width="24" height="28" rx="6"/><path transform="scale(.36)" d="${GEM}"/></g>`;
  const thing = ([glyph, name]: (typeof WORLD)[number], i: number) => {
    const [x, y] = p.things[i]!;
    return `<g class="thing">${sign(glyph, x, y - (tall ? 22 : 12), tall ? 20 : 24)}<text x="${tall ? x : x + 40}" y="${y + (tall ? 18 : 6)}">${name}</text></g>`;
  };
  return `<svg class="roomplan ${kind}" viewBox="0 0 ${p.view.join(" ")}" aria-hidden="true"><defs>${heads}<radialGradient id="core-${kind}"><stop stop-color="#fff3cf"/><stop offset=".35" stop-color="#ffc861"/><stop offset="1" stop-color="#ffc861" stop-opacity="0"/></radialGradient></defs>
${box(p.ai, 26, "cell")}${box(p.world, 26, "cell out")}${box(p.glass, 6, "glass")}
<g class="saves" data-of="rewind">${Array.from({ length: count }, (_, i) => `<g class="${i === 2 ? "chosen" : i > 2 ? "after" : ""}">${save(i)}</g>`).join("")}</g>
${p.helpers.map((h) => way("watch", p.see(h))).join("")}${p.helpers.map((h) => way("judge", p.cast(h))).join("")}
${way("limit", p.key, "key")}${p.act.map((d) => way("limit", d)).join("")}${way("stop", p.stop)}${way("rewind", p.back)}
<g class="themodel" transform="translate(${gx} ${gy})"><circle class="halo" r="${size * 24}" fill="url(#core-${kind})"/><g transform="scale(${size})"><path class="body" d="${GEM}"/><path class="facet" d="M-13-6H13M0-26V27M-13-6 0-14 13-6 0 4z"/><circle class="core" r="4.200" cy="-3"/></g></g>
${p.helpers.map(helper).join("")}
<g class="vote" data-of="judge">${box(p.vote, 18, "tray")}${five.map((i) => `<path class="wax k-${HUES[i]}" transform="translate(${vx + (tall ? 26 : 32) + i * (tall ? 23 : 27)} ${vy + vh / 2})" d="${SEAL}"/>`).join("")}<text x="${vx + vw - 18}" y="${vy + vh / 2 + 5}" text-anchor="end">Sealed vote</text></g>
<g class="portal" data-of="limit" transform="translate(${p.gate.join(" ")})"><path class="arch" d="M-44 38V-8a44 38 0 0 1 88 0v46h-18V-6a26 22 0 0 0-52 0v44z"/><path class="door" d="M-26 38V-6a26 22 0 0 1 52 0v44z"/></g>
${WORLD.map(thing).join("")}${p.labels.map(([text, x, y, side]) => `<text class="lab" x="${x}" y="${y}"${side ? ` text-anchor="${side}"` : ""}>${text}</text>`).join("")}</svg>`;
}

export const room = `<div class="room" role="img" aria-label="The AI stands alone behind one-way glass. Five helpers on the other side read its thoughts and hand in sealed verdicts. A gate stands between the AI and the world. The helpers can stop it, and load an earlier save.">${drawing(WIDE, "wide")}${drawing(TALL, "tall")}</div><div class="roomsteps" role="group" aria-label="The five parts">${STEPS.map(
  ([id, name, glyph, text], i) => `<button type="button" data-step="${id}" aria-pressed="${i === 0}">${icon(glyph)}<b>${name}</b><span>${escape(text)}</span></button>`,
).join("")}</div>`;
