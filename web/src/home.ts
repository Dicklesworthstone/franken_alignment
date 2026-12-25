/** The home page: the opening, the nine chapters in src/chapters/, and the close. */
import { agents } from "./chapters/agents";
import { attack } from "./chapters/attack";
import { evidence as proof } from "./chapters/evidence";
import { gate } from "./chapters/gate";
import { idea } from "./chapters/idea";
import { inside } from "./chapters/inside";
import { open } from "./chapters/open";
import { reviewers } from "./chapters/reviewers";
import { trust } from "./chapters/trust";
import { everything } from "./counted";
import { ideas, invariants, outside, tests } from "./facts";
import { icon, type Icon } from "./icons";
import { escape, essay, mark, repo } from "./layout";
import { chapter, evidence, title, verdict, type Chapter } from "./parts";
import { requests } from "./requests";

export const chapters: Chapter[] = [attack, idea, inside, gate, reviewers, proof, trust, agents, open];
export const homeNav = chapters.map((c) => `<a href="#${c.id}" data-spy="${c.id}" style="--tone:${c.hue}"><i aria-hidden="true"></i>${c.nav}</a>`).join("");

const stats: [glyph: Icon, value: string, label: string, to: string][] = [
  ["bug", everything.tried.toLocaleString("en-US"), "ways to cheat it, run in this tab. None gets through", "#everything"],
  ["book", String(ideas.length), "founding ideas, each one followed to where it went", "/ideas/"],
  ["shield", String(invariants.length), "rules that may never break, each with a check", "#gate"],
  ["check", tests.toLocaleString("en-US"), "tests written so far", "#open"],
  ["layers", String(outside), "outside crates, and no unsafe Rust", "#open"],
];

const picks = `<div class="picks" role="group" aria-label="Requests to try">${requests
  .map((r, i) => `<button type="button" data-request="${r.id}" aria-pressed="${i === 0}">${icon(r.glyph)}<span>${escape(r.name)}</span></button>`)
  .join("")}</div>`;
const opening = (still: (name: string) => string) => `<section class="hero" data-chapter="top" data-fig="hero">
<div class="stage"><picture><source media="(min-width: 1000px)" srcset="${still("hero")}"><img src="${still("hero-tall")}" alt="A blue crystal with a golden core, standing inside three rings of dark metal: evidence, reviewers and the gate." width="1100" height="1000" fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="ringtags" aria-hidden="true"><span>Evidence</span><span>Reviewers</span><span>Gate</span></div></div>
<div class="veil" aria-hidden="true"></div>
<div class="wrap hero-wrap"><div class="hero-copy"><p class="pill"><span class="pulse" aria-hidden="true"></span>External control for AI agents</p><h1 class="d1">${title("Keep control of an AI *smarter than you*.")}</h1><p class="lede">Your agent does the work. Everything it wants to change in the world goes through reviewers it can’t see and a gate it can’t reach. Its own state is watched while it thinks.</p><div class="cta"><a class="btn go" href="#attack">${icon("bug")}Run a real attack</a><a class="btn" href="#inside">${icon("eye")}Look inside a model</a><a class="btn bare" href="#idea">The two essays${icon("right")}</a></div></div></div>
<div class="console"><div class="wrap"><p class="console-name">${evidence("live")}<span>The project’s own Rust, running in this tab. Send something through.</span></p>${picks}${verdict()}</div></div></section>
<section class="numbers" aria-label="In numbers"><div class="wrap"><ul class="stats">${stats
  .map(([g, v, l, to]) => `<li><a href="${to}">${icon(g)}<b>${v}</b><span>${escape(l)}</span></a></li>`)
  .join("")}</ul></div></section>`;

const finale = (still: (name: string) => string) =>
  `<section class="finale"><div class="art" aria-hidden="true"><img src="${still("hero-tall")}" alt="" width="1100" height="1000" loading="lazy" decoding="async"></div><div class="wrap reveal"><h2 class="d1">${title("Find a way *past it*.")}</h2><p class="lede">The essays, the plan, the rules and the code are all public. Get something past a rule, and it becomes the next test.</p><div class="cta"><a class="btn go" href="${repo}">See it on GitHub${icon("out")}</a><a class="btn" href="#attack">${icon("bug")}Try again here</a><a class="btn bare" href="${essay.control}">Start with the first essay${icon("out")}</a></div>${mark}</div></section>`;

/** `still` gives the address of a picture in media/art/. */
export const home = (still: (name: string) => string) =>
  `${opening(still)}${chapters.map((c, i) => chapter(c, i, c.art && still(c.art))).join("")}${finale(still)}`;
