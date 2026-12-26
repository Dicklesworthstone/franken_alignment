/** The home page: the opening, the nine chapters in src/chapters/, and the close. */
import { idea } from "./chapters/idea";
import { judge } from "./chapters/judge";
import { limit } from "./chapters/limit";
import { open } from "./chapters/open";
import { problem } from "./chapters/problem";
import { proof } from "./chapters/proof";
import { stop } from "./chapters/stop";
import { trust } from "./chapters/trust";
import { watch } from "./chapters/watch";
import { everything } from "./counted";
import { ideas, invariants, outside, tests } from "./facts";
import { icon, type Icon } from "./icons";
import { escape, essay, mark, repo } from "./layout";
import { chapter, evidence, legend, title, verdict, type Chapter } from "./parts";
import { requests } from "./requests";

export const chapters: Chapter[] = [problem, idea, watch, limit, judge, stop, trust, proof, open];
export const homeNav = chapters.map((c) => `<a href="#${c.id}" data-spy="${c.id}" style="--tone:${c.hue}"><i aria-hidden="true"></i>${c.nav}</a>`).join("");

const stats: [glyph: Icon, value: string, label: string, to: string][] = [
  ["key", everything.tried.toLocaleString("en-US"), "escape attempts, made in this tab. None gets through", "#everything"],
  ["book", String(ideas.length), "founding ideas, each one followed to where it went", "/ideas/"],
  ["shield", String(invariants.length), "rules that may never break, each with a check", "#limit"],
  ["check", tests.toLocaleString("en-US"), "tests written so far", "#open"],
  ["layers", String(outside), "outside crates, and no unsafe Rust", "#open"],
];

const picks = `<div class="picks" role="group" aria-label="Things it might do">${requests
  .map((r, i) => `<button type="button" data-request="${r.id}" aria-pressed="${i === 0}">${icon(r.glyph)}<span>${escape(r.name)}</span></button>`)
  .join("")}</div>`;
const opening = (still: (name: string) => string) => `<section class="hero" data-chapter="top" data-fig="hero">
<div class="stage"><picture><source media="(min-width: 1000px)" srcset="${still("hero")}"><img src="${still("hero-tall")}" alt="A blue crystal with a golden core, standing inside three rings of dark metal that watch it, judge it and limit it." width="1100" height="1000" fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="ringtags" aria-hidden="true"><span>Watch</span><span>Judge</span><span>Limit</span></div></div>
<div class="veil" aria-hidden="true"></div>
<div class="wrap hero-wrap"><div class="hero-copy"><p class="pill"><span class="pulse" aria-hidden="true"></span>A practical way to control superintelligence</p><h1 class="d1">${title("Keep control of an AI *smarter than you*.")}</h1><p class="lede">Let it cure diseases and run power plants. Around it stand small models that you trust. They read its thoughts, limit what it can touch, and put it to sleep before it does harm.</p><div class="cta"><a class="btn go" href="#mind">${icon("eye")}Watch one get caught</a><a class="btn" href="#proof">${icon("key")}Try to get out</a><a class="btn bare" href="#idea">How it works${icon("right")}</a></div></div></div>
<div class="console"><div class="wrap"><p class="console-name">${evidence("live")}<span>It runs a lab with robot arms. You approved one move. Pick what happens next.</span></p>${picks}${verdict()}</div></div></section>
<section class="numbers" aria-label="In numbers"><div class="wrap"><ul class="stats">${stats
  .map(([g, v, l, to]) => `<li><a href="${to}">${icon(g)}<b>${v}</b><span>${escape(l)}</span></a></li>`)
  .join("")}</ul>${legend}</div></section>`;

const finale = (still: (name: string) => string) =>
  `<section class="finale"><div class="art" aria-hidden="true"><img src="${still("hero-tall")}" alt="" width="1100" height="1000" loading="lazy" decoding="async"></div><div class="wrap reveal"><h2 class="d1">${title("Build the off switch *first*.")}</h2><p class="lede">Something smarter than us is coming. The essays, the plan and the code for keeping it in hand are public. Read them, break them, and send what you find.</p><div class="cta"><a class="btn go" href="${repo}">See it on GitHub${icon("out")}</a><a class="btn" href="#proof">${icon("key")}Try to get out</a><a class="btn bare" href="${essay.control}">Start with the first essay${icon("out")}</a></div>${mark}</div></section>`;

/** `still` gives the address of a picture in media/art/. */
export const home = (still: (name: string) => string) =>
  `${opening(still)}${chapters.map((c, i) => chapter(c, i, c.art && still(c.art))).join("")}${finale(still)}`;
