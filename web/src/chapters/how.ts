/** One request, from the thought to the finished action. Each step has a small drawing, and leads to where it can be tried. */
import { icon, type Icon } from "../icons";
import { escape, plan } from "../layout";
import { copy, evidence, figure, type Chapter } from "../parts";

const GEM = "M0-26 13-6 0 27-13-6z";
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
const line = (x: number, y: number, w: number, kind = "l") => `<path class="${kind}" d="M${x} ${y}h${w}"/>`;
const tick = (x: number, y: number, kind = "ok") => `<path class="${kind}" d="m${x} ${y} 5 5 10-11"/>`;
const HEIGHTS = [18, 26, 16, 30, 22, 34, 28, 40, 32, 46, 58, 82];
/** The rough copy: every block stands for sixteen numbers. */
const shade = (i: number) => (0.18 + 0.7 * Math.abs(Math.sin(i * 12.9 + 3))).toFixed(2);

const pictures = {
  read: `${HEIGHTS.map((h, i) => `<rect class="${h > 62 ? "bad" : "col"}" x="${24 + i * 16.500}" y="${116 - h}" width="10" height="${h}" rx="3"/>`).join("")}<path class="dash" d="M16 54h208"/>`,
  small: `${range(96).map((i) => `<rect class="cell" style="opacity:${shade(i)}" x="${18 + (i % 12) * 8.500}" y="${32 + Math.floor(i / 12) * 8.500}" width="6.500" height="6.500" rx="1.500"/>`).join("")}<path class="l" d="M134 66h20m-6-6 6 6-6 6"/>${range(6).map((i) => `<rect class="cell" style="opacity:${shade(i * 16)}" x="${172 + (i % 2) * 22}" y="${33 + Math.floor(i / 2) * 22}" width="19" height="19" rx="4"/>`).join("")}`,
  ask: `<rect class="card" x="50" y="14" width="140" height="106" rx="10"/>${line(66, 36, 52, "t")}${line(66, 54, 92)}${line(66, 70, 74)}${line(66, 86, 84)}<path class="lock" d="M152 92h22a3 3 0 0 1 3 3v15a3 3 0 0 1-3 3h-22a3 3 0 0 1-3-3V95a3 3 0 0 1 3-3zM155 92v-6a8 8 0 0 1 16 0v6"/>`,
  rules: range(3)
    .map((i) => `<rect class="card" x="42" y="${18 + i * 34}" width="156" height="27" rx="8"/>${line(82, 31.5 + i * 34, [88, 64, 78][i]!)}${tick(55, 31 + i * 34)}`)
    .join(""),
  vote: `${range(5).map((i) => `<path class="gem g-${"aaabc"[i]}" transform="translate(${44 + i * 38} 36) scale(.85)" d="${GEM}"/><path class="l" d="M${44 + i * 38} 66v16"/><circle class="wax g-${"aaabc"[i]}" cx="${44 + i * 38}" cy="102" r="9"/>`).join("")}<rect class="tray" x="22" y="84" width="196" height="36" rx="12"/>`,
  gate: `${range(2)
    .map((row) => range(9).map((i) => `<rect class="cell" style="opacity:${shade(i * 7)}" x="${20 + i * 12}" y="${38 + row * 38}" width="9.500" height="16" rx="2"/>`).join(""))
    .join("")}<path class="ok" d="M66 61h12M66 67h12"/><path class="arch" d="M156 116V66a30 30 0 0 1 60 0v50h-13V67a17 17 0 0 0-34 0v49z"/><path class="t" d="M136 92h38m-7-7 7 7-7 7"/>`,
  record: `${range(4).map((i) => `<rect class="card" x="${14 + i * 55}" y="42" width="46" height="50" rx="8"/>${line(23 + i * 55, 58, 26, i === 3 ? "t" : "l")}${line(23 + i * 55, 72, 18)}${i ? `<path class="link" d="M${5 + i * 55} 67h9"/>` : ""}`).join("")}`,
};

const steps: [name: string, text: string, picture: keyof typeof pictures, part: string, tries: string, at: string][] = [
  ["Its thoughts are read", "An AI thinks in long lists of numbers. Before each word comes out, a helper checks those numbers for patterns it has learned to recognize, such as a plan to escape. If it finds one, the word never comes out.", "read", "MonitoredSampledDecoder", "Read its thoughts", "mind"],
  ["A rough copy comes first", "Reading every number in full detail all the time would cost too much. The helper starts with a rough copy, and asks for more detail only when that leaves a doubt.", "small", "RefinementMonitor", "See how closely it looks", "mind"],
  ["The AI hands in its request", "Which arm, which vial, where to, how fast. From now on the request is frozen. The AI can’t change it, only hand in another one.", "ask", "Rights::reserve", "Write a request", "exact"],
  ["Fixed rules are checked", "Plain code settles what needs no judgment. May it use this arm? Is there budget left? A request that breaks a rule ends here, and no vote can save it.", "rules", "ExactStatus", "Break a rule", "vote"],
  ["The helpers vote in secret", "Five helpers of different makes look at different evidence: thoughts, words, actions, contacts and habits. Each seals its vote before any is opened. One that stays silent counts as a stop.", "vote", "CongressReview", "Run a vote", "vote"],
  ["The gate opens, once", "At the last moment the gate compares the order with the approved one, byte for byte. It checks that nothing important has changed since, like somebody walking into the room. Then it opens for this one action.", "gate", "Rights::dispatch", "Get past the gate", "facts"],
  ["The result is written down", "The record shows if anybody changes it later. When nobody can confirm that the arm moved, it counts as moved until somebody finds out.", "record", "fa_journal", "Change the record", "after"],
];
const path = `<ol class="steps">${steps
  .map(
    ([name, text, picture, part, tries, at], i) =>
      `<li class="reveal"><svg class="draw" viewBox="0 0 240 134" aria-hidden="true">${pictures[picture]}</svg><div><h4><span class="n" aria-hidden="true">${i + 1}</span>${escape(name)}</h4><p>${copy(text)}</p><p class="made"><code>${part}</code><a class="more" href="/lab/#${at}">${escape(tries)}${icon("right")}</a></p></div></li>`,
  )
  .join("")}</ol>`;

const wrong: [glyph: Icon, name: string, line: string][] = [
  ["stop", "It’s switched off", "In the middle of a thought and without a warning, like a patient who is put under."],
  ["undo", "It wakes up earlier", "A save from before the trouble is loaded. The AI has forgotten its plan. The attempt stays on its record."],
  ["search", "The night is replayed", "Copies without any powers live through it again, until you know what it was after, and where it turned."],
  ["check", "It becomes a test", "Every later version of the AI, and of the helpers, has to pass it, so the same trick doesn’t work twice."],
];
const cycle = `<ol class="cycle">${wrong.map(([g, name, line]) => `<li>${icon(g)}<h4>${name}</h4><p>${line}</p></li>`).join("")}</ol>`;

export const how: Chapter = {
  id: "how",
  nav: "How it works",
  label: "How it works",
  hue: "#7fb0ff",
  title: "What happens when it *asks for something*.",
  thesis: "The AI runs a lab, and wants a robot arm to move a vial. It can’t move the arm itself. It has to ask, and its request goes through the seven steps below. A problem at any of them stops it. Every step exists as Rust code today, and you can try each one by hand.",
  sections: [
    {
      id: "steps",
      eyebrow: "One request",
      title: "From a thought to an action, *in seven steps*.",
      more: ["The whole plan", plan],
      body: `<div class="steps-head reveal"><p>The name under each step is the part of the code that does it.</p>${evidence("live")}</div>${path}`,
    },
    {
      id: "wrong",
      eyebrow: "When something is wrong",
      title: "Stopped, rewound, *and learned from*.",
      body: figure({ name: "cycle", still: true, todo: "What happens after a stop", kind: "design", source: "plan, sections 9.8 and 11.10", body: cycle }),
    },
  ],
};
