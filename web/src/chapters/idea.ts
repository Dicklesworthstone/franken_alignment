import { essays, ideas } from "../facts";
import { icon } from "../icons";
import { escape, essay, file } from "../layout";
import { copy, figure, type Chapter } from "../parts";

const card = (o: { kind: string; date: string; name: string; quote: string; points: string[]; to: string; count: number }) =>
  `<article class="essay ${o.kind}"><p class="micro">${o.date}</p><h4>${escape(o.name)}</h4><blockquote><p>${escape(o.quote)}</p></blockquote><ul>${o.points.map((p) => `<li>${copy(p)}</li>`).join("")}</ul><footer><a class="more" href="${o.to}">Read the essay${icon("out")}</a><span>${o.count} ideas used here</span></footer></article>`;
const pair = `<div class="essays reveal">${card({
  kind: "control",
  date: "June 20, 2024",
  name: "Some Thoughts on AI Alignment: Using AI to Control AI",
  quote: "Fundamentally external to the AI and not controlled by it.",
  points: [
    "Guardrails trained into a model can be trained back out, so the controls belong outside it.",
    "Small, narrow helper models watch the big one, down to its activations.",
    "They vote independently, and information only flows one way.",
  ],
  to: essay.control,
  count: essays.control.length,
})}${card({
  kind: "memory",
  date: "April 1, 2025",
  name: "Real-Time Introspective Compression for Transformers",
  quote: "Think of a transformer as a single-player game engine.",
  points: [
    "A model’s whole inner state is too big to keep, and most of it is redundant.",
    "A learned summary could make it small enough to save at every step.",
    "Saved states can be loaded again, compared, and branched.",
  ],
  to: essay.memory,
  count: essays.memory.length,
})}</div>`;

/** Six rows of the table "How the two essays compose" in docs/FOUNDING_IDEAS.md. `a` is the 2024 essay. */
const repairs: [from: "a" | "b", gap: string, fix: string][] = [
  ["a", "Reading every activation of every model costs too much.", "Read a compact summary, and fetch more detail only when it matters."],
  ["a", "“Reset it and make it forget” has no meaning for a transformer.", "Load a saved state from before the incident."],
  ["a", "Teaching a monitor needs examples of bad behavior, which are dangerous to produce.", "Produce them in branches where the model has no real powers."],
  ["a", "Swapped weights look the same from the outside.", "Known concepts leave a fingerprint in the activations. A different model leaves a different one."],
  ["b", "A model that can edit its own thoughts could hide from its monitors.", "Control runs one way. The model never gets a handle on the tools."],
  ["b", "Compression has to lose something, and nobody has said what may go.", "Anything that would change a safety decision has to stay."],
];
const table = `<ul class="repairs">${repairs
  .map(([from, gap, fix]) => `<li class="from-${from}"><p class="gap"><b>${from === "a" ? "2024" : "2025"}</b>${escape(gap)}</p><span aria-hidden="true">${icon("right")}</span><p class="fix"><b>${from === "a" ? "2025" : "2024"}</b>${escape(fix)}</p></li>`)
  .join("")}</ul>`;

export const idea: Chapter = {
  id: "idea",
  nav: "The idea",
  label: "Where it comes from",
  hue: "#a9b8ff",
  art: "idea",
  title: "Two essays that *finish each other*.",
  thesis: "Jeffrey Emanuel wrote both of them. One says that a powerful model has to be controlled from outside. The other says how to save a model’s state, so that it can be paused, inspected and replayed. This project turns the pair into rules a computer can check.",
  facts: [
    [String(ideas.length), "ideas taken from them"],
    ["2024", "the first essay"],
    ["2025", "the second"],
  ],
  sections: [
    { id: "essays", eyebrow: "The two essays", title: "Control from outside, and *a way to look in*.", body: pair },
    {
      id: "repairs",
      eyebrow: "How they fit",
      title: "Where one is stuck, *the other has the answer*.",
      kicker: "Later research on controlling and reading models arrived at some of the same places. The project keeps [a dated record](" + file("docs/RELATED_WORK.md") + ") of what came before the essays and what came after.",
      more: [`Follow all ${ideas.length} ideas`, "/ideas/"],
      body: figure({ name: "repairs", still: true, todo: "A gap in one essay, and the part of the other that closes it", kind: "registry", source: "docs/FOUNDING_IDEAS.md", body: table }),
    },
  ],
};
