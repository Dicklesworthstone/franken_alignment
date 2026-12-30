import { essays, ideas } from "../facts";
import { icon, type Icon } from "../icons";
import { escape, essay } from "../layout";
import { copy, figure, point, type Chapter } from "../parts";
import { room } from "./room";

const card = (o: { kind: string; date: string; name: string; asks: string; points: string[]; to: string; count: number }) =>
  `<article class="essay ${o.kind}"><p class="micro">${o.date}</p><h4>${escape(o.name)}</h4><p class="asks">${escape(o.asks)}</p><ul>${o.points.map((p) => `<li>${copy(p)}</li>`).join("")}</ul><footer><a class="more" href="${o.to}">Read the essay${icon("out")}</a><span><b>${o.count}</b> ideas used here</span></footer></article>`;
/** What one essay is missing, and the other one has. */
const joins: [glyph: Icon, name: string, text: string][] = [
  ["eye", "Reading every thought becomes affordable", "The first essay wants helpers who read all of it, which is far too much data. The second makes a thought small enough to store and read."],
  ["undo", "Stopping it becomes a fresh start", "The first essay wants a stopped AI to forget what happened. The second saves its mind like a game, so you can load an earlier point."],
];
const pair = `<div class="essays reveal">${card({
  kind: "control",
  date: "June 20, 2024",
  name: "Some Thoughts on AI Alignment: Using AI to Control AI",
  asks: "How can we control an AI that is smarter than everybody who guards it?",
  points: ["Its good behavior can be removed, so don’t rely on it.", "Let many small AIs watch it from outside, thoughts included.", "They vote alone and in secret. It never gets to argue, and they can switch it off."],
  to: essay.control,
  count: essays.control.length,
})}${card({
  kind: "memory",
  date: "April 1, 2025",
  name: "Real-Time Introspective Compression for Transformers",
  asks: "Can we save what a model is thinking, and come back to it?",
  points: ["A model’s thoughts are gone as soon as it has had them.", "They follow patterns, so a second small model can compress them.", "Then you can save them, read them, rewind them, and let them run again another way."],
  to: essay.memory,
  count: essays.memory.length,
})}</div><ul class="joins reveal">${joins.map(([g, h, t]) => `<li>${icon(g)}<div><h4>${h}</h4><p>${t}</p></div></li>`).join("")}</ul>`;

export const idea: Chapter = {
  id: "idea",
  nav: "The idea",
  label: "The idea",
  hue: "#a9b8ff",
  art: "idea",
  title: "Put the controls *around the AI*, where it can’t reach them.",
  thesis: "No country manages to make every person good. It copes, with witnesses, courts and locked doors, and those work on clever criminals too. In 2024 Jeffrey Emanuel proposed to treat a superintelligence the same way: expect the worst, and build the controls outside it. FrankenAlignment builds that system.",
  sections: [
    {
      id: "room",
      eyebrow: "The five parts",
      title: "Watch, judge, limit, stop, *rewind*.",
      body:
        figure({
          name: "room",
          todo: "Pick a part to see where it stands and what it does",
          kind: "design",
          source: "both essays",
          body: room,
        }) +
        point("How can weak guards hold a strong mind?", "They never have to win against it. They read its thoughts, where it can’t choose its words. It gets no chance to argue with them. And the gate isn’t clever at all: it compares two orders, letter by letter."),
    },
    {
      id: "essays",
      eyebrow: "Where it comes from",
      title: "Two essays that *complete each other*.",
      more: [`All ${ideas.length} ideas in them`, "/ideas/"],
      body: pair,
    },
  ],
};
