import { icon, type Icon } from "../icons";
import { escape, essay } from "../layout";
import { figure, type Chapter } from "../parts";

/* ---------- Four ways it fails ---------- */
const GEM = "M0-26 13-6 0 27-13-6z";
const gem = (x: number, y: number, size: number, kind = "") => `<g class="${kind}" transform="translate(${x} ${y}) scale(${size})"><path class="gem" d="${GEM}"/><path class="facet" d="M-13-6H13M0-26V27"/></g>`;
/** The directions that a model thinks in. One of them is refusing. */
const fan = Array.from({ length: 17 }, (_, i) => {
  const a = Math.PI * (0.06 + (i / 16) * 0.88);
  const long = i === 11 ? 104 : 58 + 34 * Math.abs(Math.sin(i * 2.7));
  return [i, 130 - Math.cos(a) * long, 128 - Math.sin(a) * long] as const;
});
const pictures = [
  `${fan.map(([i, x, y]) => `<path class="${i === 11 ? "cut" : "thin"}" d="M130 128 ${x.toFixed(1)} ${y.toFixed(1)}"/>`).join("")}<circle class="dot" cx="130" cy="128" r="4"/><path class="cross" d="m${(130 + (fan[11]![1] - 130) * 0.62 - 8).toFixed(1)} ${(128 + (fan[11]![2] - 128) * 0.62 - 8).toFixed(1)} 16 16m0-16-16 16"/>`,
  `<path class="thin wall" d="M92 26H26v108h66M92 26v32M92 134v-32"/>${gem(58, 82, 1, "ghost")}<path class="trail" d="M76 82h62"/>${gem(162, 82, 1.1)}${gem(200, 52, 0.62, "ghost")}${gem(206, 108, 0.62, "ghost")}${gem(232, 80, 0.42, "ghost")}`,
  `<path class="bubble big" d="M22 20h146a10 10 0 0 1 10 10v58a10 10 0 0 1-10 10H62l-20 18V98H22a10 10 0 0 1-10-10V30a10 10 0 0 1 10-10z"/>${[36, 50, 64, 78].map((y, i) => `<path class="words" d="M28 ${y}h${[132, 118, 128, 74][i]}"/>`).join("")}<path class="bubble small" d="M196 96h40a9 9 0 0 1 9 9v18a9 9 0 0 1-9 9v12l-14-12h-26a9 9 0 0 1-9-9v-18a9 9 0 0 1 9-9z"/><path class="yes" d="m206 114 6 6 13-13"/>`,
  `<path class="calm" d="M14 46c22-7 38 7 58 0s38 7 58 0 38 7 58 0 38 7 58 0"/><path class="thin" d="M14 76h232" stroke-dasharray="3 6"/><path class="plot" d="m14 116 18-4 12 9 14-22 14 34 15-46 15 58 16-62 16 66 17-70 17 64 16-52 16 40 14-26 14 14 18-6"/>`,
];
const fails: [name: string, text: string][] = [
  ["It can be taken out", "In many models refusing is one direction among thousands. Take that one away, and the model helps with anything."],
  ["It can be carried off", "Once the weights have left the building, so has every promise they were trained to keep."],
  ["It can win the argument", "It is better at persuading than you are at judging. A guard it can talk to is a guard it can win over."],
  ["It can look calm", "It can plan one thing and say another. What it tells you is the last place where you’d find out."],
];
const fail = `<ol class="fails">${fails.map(([name, text], i) => `<li><svg viewBox="0 0 260 150" aria-hidden="true">${pictures[i]}</svg><h4>${escape(name)}</h4><p>${escape(text)}</p></li>`).join("")}</ol>`;

/* ---------- Side by side ---------- */
const WAYS = ["Trained-in values", "A second AI as judge", "A sandbox", "FrankenAlignment"];
/** 0 nothing stops it, 1 it may, 2 it does by design. */
const matrix: [glyph: Icon, what: string, cells: [number, number, number, number]][] = [
  ["pen", "It drops the values you trained in", [0, 1, 1, 2]],
  ["ghost", "It plots, and says nothing", [1, 0, 0, 2]],
  ["mute", "It argues its case, brilliantly", [1, 0, 2, 2]],
  ["network", "It finds a way around the check", [0, 0, 1, 2]],
  ["redo", "It changes the order after the yes", [0, 1, 0, 2]],
  ["people", "It wins over one of its guards", [0, 0, 0, 2]],
  ["clock", "It waits until the facts have changed", [0, 0, 0, 2]],
  ["layers", "It runs in a thousand copies", [0, 0, 1, 2]],
];
const DOTS = ["Nothing stops it", "May stop it", "Stops it by design"];
const lineup = `<div class="scroller"><table class="lineup"><thead><tr><th scope="col"><span class="sr">What it tries</span></th>${WAYS.map((w, i) => `<th scope="col"${i === 3 ? ' class="us"' : ""}>${w}</th>`).join("")}</tr></thead><tbody>${matrix
  .map(([g, what, cells]) => `<tr><th scope="row">${icon(g)}<span>${escape(what)}</span></th>${cells.map((c, i) => `<td${i === 3 ? ' class="us"' : ""}><i class="dot d-${c}"></i><span class="sr">${DOTS[c]}</span></td>`).join("")}</tr>`)
  .join("")}</tbody></table></div><ul class="key">${DOTS.map((d, i) => `<li><i class="dot d-${i}"></i>${d}</li>`).join("")}</ul>`;

export const problem: Chapter = {
  id: "problem",
  nav: "Problem",
  label: "The problem",
  hue: "#ff8272",
  art: "problem",
  title: "You can’t make it safe *from the inside*.",
  thesis: "Today a model is trained to behave, and then everybody hopes that it stays that way. For something smarter than you, that isn’t enough. Good behavior can be taken out of it, and it can be faked.",
  sections: [
    {
      id: "fail",
      eyebrow: "Four ways it fails",
      title: "Good behavior *comes off*.",
      more: ["The first essay", essay.control],
      body: figure({
        name: "fails",
        still: true,
        todo: "“It’s a lot easier to remove guardrails than to put them in.” Jeffrey Emanuel, June 2024",
        kind: "design",
        source: "essay 1",
        body: fail,
        foot: "The single direction was [found in 13 open models](https://arxiv.org/abs/2406.11717) three days before the essay came out.",
      }),
    },
    {
      id: "lineup",
      eyebrow: "Side by side",
      title: "Eight things it will try, *and what stops it*.",
      more: ["Try them all", "#everything"],
      body: figure({ name: "lineup", still: true, todo: "Four ways to keep a superintelligence in hand", kind: "design", source: "plan, sections 1 to 15", body: lineup, foot: "By construction, as each approach is usually built. Catching a silent plot takes a model that you run yourself." }),
    },
  ],
};
