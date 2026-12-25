/** The home page: the opening, the eight chapters in src/chapters/, and the close. */
import { agents } from "./chapters/agents";
import { evidence as proof } from "./chapters/evidence";
import { gate } from "./chapters/gate";
import { idea } from "./chapters/idea";
import { inside } from "./chapters/inside";
import { reviewers } from "./chapters/reviewers";
import { status } from "./chapters/status";
import { why } from "./chapters/why";
import { gateRun, ideas, invariants, outside, threats } from "./facts";
import { icon, type Icon } from "./icons";
import { escape, essay, mark, repo } from "./layout";
import { chapter, evidence, title, verdict, type Chapter } from "./parts";
import { requests } from "./requests";

export const chapters: Chapter[] = [why, idea, gate, reviewers, proof, inside, agents, status];
export const homeNav = chapters.map((c) => `<a href="#${c.id}" data-spy="${c.id}" style="--tone:${c.hue}"><i aria-hidden="true"></i>${c.nav}</a>`).join("");

const stats: [glyph: Icon, value: string, label: string, to: string][] = [
  ["book", String(ideas.length), "ideas from two essays, each followed to where it went", "/ideas/"],
  ["shield", String(invariants.length), "rules that may never break, each with a reference check", "#gate"],
  ["bug", String(threats), "attacks in the threat model, with what is left after each defense", "#status"],
  ["layers", String(outside), "outside crates, and no unsafe Rust", "#status"],
  ["check", String(gateRun.passed), `tests passed in the last full check, ${gateRun.date}`, "#status"],
];

const picks = `<div class="picks" role="group" aria-label="Requests to try">${requests
  .map((r, i) => `<button type="button" data-request="${r.id}" aria-pressed="${i === 0}">${icon(r.glyph)}<span>${escape(r.name)}</span></button>`)
  .join("")}</div>`;
const opening = (still: (name: string) => string) => `<section class="hero" data-chapter="top" data-fig="hero">
<div class="stage"><picture><source media="(min-width: 1000px)" srcset="${still("hero")}"><img src="${still("hero-tall")}" alt="A blue crystal with a golden core, standing inside three rings of dark metal: evidence, reviewers and the gate." width="1100" height="1000" fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="ringtags" aria-hidden="true"><span>Evidence</span><span>Reviewers</span><span>Gate</span></div></div>
<div class="veil" aria-hidden="true"></div>
<div class="wrap hero-wrap"><div class="hero-copy"><p class="pill"><span class="pulse" aria-hidden="true"></span>External control for AI agents</p><h1 class="d1">${title("Keep control of an AI *smarter than you*.")}</h1><p class="lede">FrankenAlignment goes between an AI agent and everything it can change. The agent proposes one exact action, reviewers it can’t see judge the evidence, and a gate it can’t reach decides. When the evidence falls short, nothing goes out.</p><div class="cta"><a class="btn go" href="#edit">${icon("bug")}Try to get past it</a><a class="btn" href="#idea">${icon("book")}The two essays behind it</a></div><p class="hero-note">The rules run today as reference code in Rust. The production gate is <a class="txt" href="#status">still to come</a>.</p></div></div>
<div class="console"><div class="wrap"><p class="console-name">${evidence("recorded")}<span>Send something through and see what stops it</span></p>${picks}${verdict()}</div></div></section>
<section class="numbers" aria-label="In numbers"><div class="wrap"><ul class="stats">${stats
  .map(([g, v, l, to]) => `<li><a href="${to}">${icon(g)}<b>${v}</b><span>${escape(l)}</span></a></li>`)
  .join("")}</ul></div></section>`;

const finale = (still: (name: string) => string) =>
  `<section class="finale"><div class="art" aria-hidden="true"><img src="${still("hero-tall")}" alt="" width="1100" height="1000" loading="lazy" decoding="async"></div><div class="wrap reveal"><h2 class="d1">${title("Find a way *past it*.")}</h2><p class="lede">The essays, the plan, the rules, the code and the list of what is still missing are all public. If something gets past one of the rules, the project wants to hear about it.</p><div class="cta"><a class="btn go" href="${repo}">See it on GitHub${icon("out")}</a><a class="btn" href="${essay.control}">Start with the first essay</a></div>${mark}</div></section>`;

/** `still` gives the address of a picture in media/art/. */
export const home = (still: (name: string) => string) =>
  `${opening(still)}${chapters.map((c, i) => chapter(c, i, c.art && still(c.art))).join("")}${finale(still)}`;
