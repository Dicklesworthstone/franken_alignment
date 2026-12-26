/** The home page: the opening, the short version, the seven chapters of the story, and the close. */
import { different } from "./chapters/different";
import { how } from "./chapters/how";
import { idea } from "./chapters/idea";
import { problem } from "./chapters/problem";
import { proof } from "./chapters/proof";
import { questions } from "./chapters/questions";
import { scenarios } from "./chapters/scenarios";
import { icon, type Icon } from "./icons";
import { escape, essay, mark, repo } from "./layout";
import { chapter, evidence, title, verdict, type Chapter } from "./parts";
import { requests } from "./requests";

export const chapters: Chapter[] = [problem, idea, how, scenarios, different, proof, questions];
export const homeNav = `${chapters.map((c) => `<a href="#${c.id}" data-spy="${c.id}" style="--tone:${c.hue}"><i aria-hidden="true"></i>${c.nav}</a>`).join("")}<a href="/lab/">The lab</a>`;

const picks = `<div class="picks" role="group" aria-label="What if">${requests
  .map((r, i) => `<button type="button" data-request="${r.id}" aria-pressed="${i === 0}">${icon(r.glyph)}<span>${escape(r.name)}</span></button>`)
  .join("")}</div>`;
const opening = (still: (name: string) => string) => `<section class="hero" data-chapter="top" data-fig="hero">
<div class="stage"><picture><source media="(min-width: 1000px)" srcset="${still("hero")}"><img src="${still("hero-tall")}" alt="A blue crystal with a golden core, standing inside three rings of dark metal that watch it, judge it and limit it." width="1100" height="1000" fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="ringtags" aria-hidden="true"><span>Watch</span><span>Judge</span><span>Limit</span></div></div>
<div class="veil" aria-hidden="true"></div>
<div class="wrap hero-wrap"><div class="hero-copy"><p class="pill"><span class="pulse" aria-hidden="true"></span>A control system for superintelligence</p><h1 class="d1">${title("Keep control of an AI *smarter than you*.")}</h1><p class="lede">FrankenAlignment stands around a powerful AI and keeps it in check. It reads the AI’s thoughts as they form, checks every action before it happens, and can switch the AI off and rewind it.</p><div class="cta"><a class="btn go" href="#problem">${icon("down")}What problem does it solve?</a><a class="btn" href="#scenarios">${icon("play")}See it in four scenarios</a></div></div></div>
<div class="console"><div class="wrap"><p class="console-name">${evidence("live")}<span>An example: an AI runs a lab. You allowed its robot arm to make one move. What if…</span></p>${picks}${verdict()}</div></div></section>`;

const brief: [glyph: Icon, name: string, text: string, link: string, to: string][] = [
  [
    "bolt",
    "The problem",
    "Companies are racing to build an AI that is smarter than any person. We’ll want it for the hardest jobs there are, and those come with access to labs, power grids and money. But nobody knows how to check the work of something smarter than they are, or how to be sure what it’s really after.",
    "What can go wrong",
    "#problem",
  ],
  [
    "gate",
    "What we do about it",
    "We assume that it may turn against us one day, and put the controls around it, where it can’t reach them. Small AIs that we trust read its thoughts and vote in secret. A gate lets through only what was approved. If something is wrong, it’s stopped in the middle of a thought, and rewound.",
    "How it works",
    "#how",
  ],
  [
    "star",
    "What’s different",
    "Most work on AI safety tries to give the AI good values, and then trusts them. This keeps working when the values fail, because nothing in it depends on the AI wanting to behave. It can’t argue its way out either, because nobody who decides can hear it.",
    "Compared with other approaches",
    "#different",
  ],
];
const short = `<section class="brief" aria-labelledby="brief-title"><div class="wrap"><h2 id="brief-title" class="micro">The short version</h2><ol>${brief
  .map(([g, name, text, link, to]) => `<li>${icon(g)}<h3>${escape(name)}</h3><p>${escape(text)}</p><a class="more" href="${to}">${escape(link)}${icon("right")}</a></li>`)
  .join("")}</ol></div></section>`;

const finale = (still: (name: string) => string) =>
  `<section class="finale"><div class="art" aria-hidden="true"><img src="${still("hero-tall")}" alt="" width="1100" height="1000" loading="lazy" decoding="async"></div><div class="wrap reveal"><h2 class="d1">${title("Build the off switch *first*.")}</h2><p class="lede">Something smarter than us is coming. The essays, the plan and the code for keeping it under control are public. Read them, try to break them, and send what you find.</p><div class="cta"><a class="btn go" href="${repo}">See it on GitHub${icon("out")}</a><a class="btn" href="/lab/">${icon("key")}Try every part</a><a class="btn bare" href="${essay.control}">Start with the first essay${icon("out")}</a></div>${mark}</div></section>`;

/** `still` gives the address of a picture in media/art/. */
export const home = (still: (name: string) => string) => `${opening(still)}${short}${chapters.map((c, i) => chapter(c, i, c.art && still(c.art))).join("")}${finale(still)}`;
