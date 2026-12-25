/** /ideas/: every idea of the two essays, what the plan adds to it, and where it went. */
import { essays, ideas, syntheses, type Idea } from "./facts";
import { icon } from "./icons";
import { escape, essay, file } from "./layout";
import { title } from "./parts";

/** The registry's own words, without their Markdown. */
const plain = (s: string) => escape(s).replaceAll("`", "").replaceAll("**", "").replaceAll("\\|", "|");
const KINDS = [
  ["rule", "rules", "registry/invariants.json"],
  ["hypothesis", "hypotheses", "registry/claims.json"],
  ["task", "tasks", "registry/roadmap.json"],
] as const;
function refs(i: { invariants: string[]; hypotheses?: string[]; packets: string[] }) {
  const ids = [i.invariants, i.hypotheses ?? [], i.packets];
  const items = KINDS.flatMap(([one, many, at], k) => {
    const n = ids[k]!.length;
    return n ? [`<li><a href="${file(at)}" title="${escape(ids[k]!.join(", "))}">${n} ${n === 1 ? one : many}</a></li>`] : [];
  });
  return items.length ? `<ul class="refs">${items.join("")}</ul>` : "";
}
const entry = (i: Idea) =>
  `<li class="idea" id="${i.id.toLowerCase()}"><p class="micro">${i.id} <span>${escape(i.locator)}</span></p><h3>${plain(i.idea)}</h3><p>${plain(i.adds)}</p>${refs(i)}</li>`;
const half = (kind: "control" | "memory", date: string, name: string, line: string) =>
  `<section class="half ${kind}" id="${kind}" aria-labelledby="${kind}-title"><header><p class="micro">${date}</p><h2 class="d3" id="${kind}-title">${escape(name)}</h2><p class="kicker">${escape(line)}</p><a class="more" href="${essay[kind]}">Read the essay${icon("out")}</a></header><ol class="idealist">${essays[kind].map(entry).join("")}</ol></section>`;
const together = `<section class="half both" id="together" aria-labelledby="together-title"><header><p class="micro">Neither essay alone</p><h2 class="d3" id="together-title">What they make possible together</h2><p class="kicker">${syntheses.length} mechanisms need ideas from more than one place.</p></header><ol class="idealist">${syntheses
  .map(
    (s) =>
      `<li class="idea" id="${s.id.toLowerCase()}"><p class="micro">${s.id}</p><h3>${plain(s.synthesis)}</h3><ul class="refs from">${s.combines.map((c) => `<li><a href="#${c.toLowerCase()}">${c}</a></li>`).join("")}</ul>${refs(s)}</li>`,
  )
  .join("")}</ol></section>`;

/** `art` is the address of the picture beside the title. */
export const ideasPage = (art: string) =>
  `<div class="wrap ideas"><header class="ideas-head"><div class="art" aria-hidden="true"><img src="${art}" alt="" width="1100" height="900" decoding="async"></div><p class="kick"><span class="joint" aria-hidden="true"></span>The founding ideas</p><h1 class="d2">${title(`${ideas.length} ideas, and *where each one went*.`)}</h1><p class="lede">FrankenAlignment starts from two essays by Jeffrey Emanuel. This page lists every idea it took from them, what had to be added so that the idea holds against a model that has read it, and how many rules, hypotheses and tasks carry it now. The entries are in the project’s own technical words.</p><nav class="index" aria-label="On this page"><a href="#control">Control from outside</a><a href="#memory">A way to look in</a><a href="#together">Only together</a></nav></header>${half("control", "June 20, 2024", "Some Thoughts on AI Alignment: Using AI to Control AI", "Put the controls outside the model, in the hands of many small, independent watchers.")}${half("memory", "April 1, 2025", "Real-Time Introspective Compression for Transformers", "Make a model’s inner state small enough to save, load, compare and search.")}${together}</div>`;

export const missing = `<div class="wrap missing"><p class="kick"><span class="joint" aria-hidden="true"></span>404</p><h1 class="d2">${title("This page is *absent*.")}</h1><p class="lede">It was looked for, and it isn’t here. That is a real answer, one of six the system can give.</p><div class="cta"><a class="btn go" href="/">Go to the start</a><a class="btn" href="/#kinds">See the other five</a></div></div>`;
