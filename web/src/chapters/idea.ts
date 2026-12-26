import { essays, ideas, syntheses } from "../facts";
import { icon } from "../icons";
import { escape, essay, file } from "../layout";
import { copy, embed, figure, type Chapter } from "../parts";
import { room } from "./room";

const card = (o: { kind: string; date: string; name: string; quote: string; points: string[]; to: string; count: number }) =>
  `<article class="essay ${o.kind}"><p class="micro">${o.date}</p><h4>${escape(o.name)}</h4><blockquote><p>${escape(o.quote)}</p></blockquote><ul>${o.points.map((p) => `<li>${copy(p)}</li>`).join("")}</ul><footer><a class="more" href="${o.to}">Read the essay${icon("out")}</a><span><b>${o.count}</b> ideas used here</span></footer></article>`;
const pair = `<div class="essays reveal">${card({
  kind: "control",
  date: "June 20, 2024",
  name: "Some Thoughts on AI Alignment: Using AI to Control AI",
  quote: "Peering into its brain before these activations are finally turned into coherent ‘thoughts’.",
  points: ["No model is safe because of what is inside it.", "Small, narrow helpers watch the smart one from outside, thoughts included.", "They vote alone, it can’t plead, and they can put it under."],
  to: essay.control,
  count: essays.control.length,
})}${card({
  kind: "memory",
  date: "April 1, 2025",
  name: "Real-Time Introspective Compression for Transformers",
  quote: "Think of a transformer as a single-player game engine.",
  points: ["A model’s thoughts vanish as fast as it has them.", "Pressed small, they can be kept at every step.", "Then you can read them, rewind them and run them again."],
  to: essay.memory,
  count: essays.memory.length,
})}</div>`;

/** Each idea of registry/founding_concordance.json in a few words. */
const NAMES: Record<string, string> = {
  "FI-A01": "Refusals come off",
  "FI-A02": "Control from outside",
  "FI-A03": "Small, narrow helpers",
  "FI-A04": "Read every word out",
  "FI-A05": "Read it before it speaks",
  "FI-A06": "Evidence, then a vote",
  "FI-A07": "Helpers that differ",
  "FI-A08": "Votes with weights",
  "FI-A09": "Real consequences",
  "FI-A10": "Learn from bad runs",
  "FI-A11": "Honeypots",
  "FI-A12": "Unmask the model",
  "FI-A13": "False alarms cost",
  "FI-A14": "Sealed votes",
  "FI-A15": "Closed doors",
  "FI-A16": "No way to plead",
  "FI-A17": "Pay for control",
  "FI-A18": "No safety theater",
  "FI-I01": "It can’t see itself",
  "FI-I02": "States have a shape",
  "FI-I03": "Save it like a game",
  "FI-I04": "A sidecar encoder",
  "FI-I05": "State plus cache",
  "FI-I06": "Two losses at once",
  "FI-I07": "Keep the behavior",
  "FI-I08": "A codec per layer",
  "FI-I09": "Rewind a decision",
  "FI-I10": "Steer the thinking",
  "FI-I11": "Trace the drift",
  "FI-I12": "Edit a state",
  "FI-I13": "Cheap checkpoints",
  "FI-I14": "Know what it costs",
  "FI-I15": "Version control",
  "FI-I16": "Practice and coach",
  "FI-I17": "Distill a strategy",
  "FI-I18": "Language as debugger",
  "FI-I19": "Branch, score, retry",
  "FI-I20": "Improve by replay",
};
/** Each synthesis of the same file: what it is called here, and what it says. */
const JOINED: Record<string, [name: string, says: string]> = {
  "FS-01": ["Look closer on demand", "Helpers read a small copy of its thoughts first, and pay for detail only when the copy can’t settle it. That makes watching every thought affordable."],
  "FS-02": ["Make it forget", "The helpers can order a rewind to an earlier save. The count of incidents is kept outside, where the model can’t see it."],
  "FS-03": ["One-way control", "The tools that study and steer a model’s thinking stay out of that model’s hands."],
  "FS-04": ["Rehearse the crime", "Bad behavior is provoked in branches that hold no powers. Every case teaches the watchers what to look for."],
  "FS-05": ["Spot the mask", "When what a model does keeps surprising the state it came from, the surprise adds up until somebody looks."],
  "FS-06": ["Keep what decides", "A summary of the state may lose anything except what would change a safety decision."],
  "FS-07": ["Know who it is", "Known concepts leave a fingerprint in the activations, so swapped weights give themselves away."],
  "FS-08": ["Test the watchers", "Traps go into live work, and the share that slips through grades the model, the helpers and the controls every week."],
  "FS-09": ["Check its story", "What a model says about itself is compared with what its state shows."],
};
for (const { id } of [...ideas, ...syntheses]) if (!NAMES[id] && !JOINED[id]) throw Error(`${id} has no short name`);
const side = (kind: "control" | "memory", year: string) =>
  `<div class="loom-side s-${kind}"><p class="micro">${year}</p><ul>${essays[kind].map((i) => `<li data-idea="${i.id}"><a href="/ideas/#${i.id.toLowerCase()}">${NAMES[i.id]}</a></li>`).join("")}</ul></div>`;
const loom = `<div class="loom"><svg class="threads" aria-hidden="true"></svg>${side("control", "2024")}<div class="loom-mid" role="group" aria-label="What they make possible together">${syntheses
  .map((s) => `<button type="button" data-join="${s.id}" aria-pressed="false">${escape(JOINED[s.id]![0])}</button>`)
  .join("")}</div>${side("memory", "2025")}</div><div class="loom-say" aria-live="polite"><h4 data-name></h4><p data-says></p></div>${embed("joins", Object.fromEntries(syntheses.map((s) => [s.id, { name: JOINED[s.id]![0], says: JOINED[s.id]![1], from: s.combines }])))}`;

export const idea: Chapter = {
  id: "idea",
  nav: "The idea",
  label: "The idea",
  hue: "#a9b8ff",
  art: "idea",
  title: "Control it *from outside*.",
  thesis: "Nobody outwits every criminal, and societies cope: with witnesses, courts and locked doors. Jeffrey Emanuel’s two essays do the same for an AI that is smarter than all of its guards. FrankenAlignment builds both of them as one system.",
  facts: [
    [String(ideas.length), "founding ideas"],
    [String(syntheses.length), "mechanisms woven from them"],
  ],
  sections: [
    {
      id: "room",
      eyebrow: "How it works",
      title: "Everything that guards it *stands outside it*.",
      body: figure({
        name: "room",
        todo: "Pick a part to see what it does",
        kind: "design",
        source: "both essays",
        body: room,
        foot: "The helpers don’t have to be as smart as the model. A lock doesn’t have to outwit anybody, and a sealed vote can’t be talked round.",
      }),
    },
    { id: "essays", eyebrow: "The two essays", title: "A cage with *a window in it*.", body: pair },
    {
      id: "loom",
      eyebrow: "How they fit",
      title: "How the two essays *became nine mechanisms*.",
      more: [`All ${ideas.length} ideas`, "/ideas/"],
      body: figure({
        name: "loom",
        todo: "Pick a mechanism to see the ideas it is made of",
        kind: "registry",
        source: "registry/founding_concordance.json",
        body: loom,
        foot: `Later research arrived at some of the same places. [A dated record](${file("docs/RELATED_WORK.md")}) shows what came before the essays and what came after.`,
      }),
    },
  ],
};
