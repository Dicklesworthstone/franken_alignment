/** Pieces of HTML that the chapters are put together from. */
import { engine } from "./facts";
import { icon, type Icon } from "./icons";
import { escape } from "./layout";

/** A heading with one phrase picked out: `It approves *this exact action*.` */
export const title = (s: string) => escape(s).replace(/\*(.+?)\*/g, '<em class="g">$1</em>');

/** Inline copy: **bold** and [links](url). */
export const copy = (s: string) =>
  escape(s)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\[(.+?)\]\((.+?)\)/g, (_, text, to) => `<a class="txt" href="${to}">${text}</a>`);

/** How a figure knows what it shows. */
export type Evidence = "live" | "recorded" | "registry" | "design";
const EVIDENCE: Record<Evidence, [text: string, title: string]> = {
  live: ["Live", `The project's own Rust at commit ${engine.commit.slice(0, 8)}, compiled to WebAssembly and running in this tab`],
  recorded: ["Recorded", "Written by the small model that runs in this site, and checked again before every release"],
  registry: ["From source", "Taken from the repository when this page was built"],
  design: ["Design", "How it works in the published plan"],
};
/** What the three tags on the figures mean, said once. */
export const legend = `<ul class="legend">${(
  [
    ["live", "the project’s own code, running in this tab"],
    ["registry", "read from the repository"],
    ["design", "from the published plan"],
  ] as const
)
  .map(([kind, means]) => `<li><span class="evd evd-${kind}">${EVIDENCE[kind][0]}</span>${means}</li>`)
  .join("")}</ul>`;
export const evidence = (kind: Evidence, source?: string) =>
  `<span class="tags">${source ? `<code class="src">${escape(source)}</code>` : ""}<span class="evd evd-${kind}" title="${escape(EVIDENCE[kind][1])}">${EVIDENCE[kind][0]}</span></span>`;

export interface Figure {
  /** The module in src/figures/ that runs it. */
  name: string;
  /** What to do with it, or what it shows, in one line. */
  todo: string;
  kind: Evidence;
  source?: string;
  body: string;
  foot?: string;
  /** A drawing that needs no script. */
  still?: boolean;
}
export const figure = (f: Figure) =>
  `<figure class="fig fig-${f.name} reveal"${f.still ? "" : ` data-fig="${f.name}"`}><figcaption class="fig-head"><p class="todo">${copy(f.todo)}</p>${evidence(f.kind, f.source)}</figcaption><div class="fig-body">${f.body}</div>${f.foot ? `<p class="fig-foot">${copy(f.foot)}</p>` : ""}</figure>`;

export interface Section {
  id: string;
  eyebrow: string;
  title: string;
  kicker?: string;
  /** Where the sources go into it: what the link says, and where it leads. */
  more?: [text: string, to: string];
  body: string;
}
export interface Chapter {
  id: string;
  /** Its name in the header. */
  nav: string;
  label: string;
  /** Its color, as #rrggbb. */
  hue: string;
  /** The rendered object beside its title: media/art/<art>.webp. */
  art?: string;
  title: string;
  thesis: string;
  /** The numbers under its title. */
  facts?: [value: string, label: string][];
  sections: Section[];
}
/** For colors that need an opacity: `rgb(var(--wash) / 0.1)`. */
export const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(" ");
const section = (s: Section) =>
  `<section class="sec" id="${s.id}" aria-labelledby="${s.id}-title"><div class="wrap"><header class="sec-head reveal"><div><p class="kick small"><span class="joint" aria-hidden="true"></span>${escape(s.eyebrow)}</p><h3 class="d3" id="${s.id}-title">${title(s.title)}</h3>${s.kicker ? `<p class="kicker">${copy(s.kicker)}</p>` : ""}</div>${s.more ? `<a class="more" href="${s.more[1]}">${escape(s.more[0])}${icon("right")}</a>` : ""}</header>${s.body}</div></section>`;
export const chapter = (c: Chapter, i: number, art?: string) =>
  `<div class="chapter" data-chapter="${c.id}" style="--tone:${c.hue};--wash:${rgb(c.hue)}"><span class="suture" aria-hidden="true"></span><section class="opener${art ? "" : " plain"}" id="${c.id}" aria-labelledby="${c.id}-title">${art ? `<div class="art" aria-hidden="true"><img src="${art}" alt="" width="1100" height="900" loading="lazy" decoding="async"></div>` : ""}<div class="wrap"><div class="opener-copy reveal"><p class="kick"><span class="no" aria-hidden="true">${String(i + 1).padStart(2, "0")}</span>${escape(c.label)}</p><h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p>${c.facts ? `<dl class="figures">${c.facts.map(([v, l]) => `<div><dt>${escape(l)}</dt><dd>${v}</dd></div>`).join("")}</dl>` : ""}${c.sections.length > 1 ? `<ul class="index">${c.sections.map((s) => `<li><a href="#${s.id}">${escape(s.eyebrow)}</a></li>`).join("")}</ul>` : ""}</div></div></section>${c.sections.map(section).join("")}</div>`;

/** Three or four short facts in a row, each with a sign. */
export const notes = (list: [glyph: Icon, heading: string, text: string][]) =>
  `<ul class="notes reveal">${list.map(([g, h, t]) => `<li>${icon(g)}<h4>${escape(h)}</h4><p>${copy(t)}</p></li>`).join("")}</ul>`;

/** What a chapter comes down to, in large letters. */
export const point = (heading: string, text: string) => `<div class="point reveal"><h4>${escape(heading)}</h4><p>${copy(text)}</p></div>`;

export const button = (label: string, attrs: string, glyph?: Icon, kind = "") =>
  `<button type="button" class="btn sm ${kind}" ${attrs}>${glyph ? icon(glyph) : ""}<span>${escape(label)}</span></button>`;

/** A row of buttons of which one is chosen. */
export const seg = (name: string, label: string, options: [value: string, text: string][], chosen = options[0]![0]) =>
  `<div class="seg" role="group" aria-label="${escape(label)}" data-seg="${name}">${options
    .map(([v, text]) => `<button type="button" data-v="${v}" aria-pressed="${v === chosen}">${escape(text)}</button>`)
    .join("")}</div>`;

/** Where a figure says what came of it: a word, the crate's own name for it, and a sentence. */
export const verdict = (extra = "") =>
  `<div class="verdict" data-verdict><p class="outcome" role="status"><b data-word></b><code data-code></code><span data-say></span></p>${extra ? `<div class="btnrow">${extra}</div>` : ""}</div>`;

/** Data a figure reads from its own markup. */
export const embed = (name: string, data: unknown) =>
  `<script type="application/json" data-embed="${name}">${JSON.stringify(data).replaceAll("<", "\\u003c")}</script>`;
