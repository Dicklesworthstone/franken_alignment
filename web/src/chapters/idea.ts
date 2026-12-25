import { essays, ideas, syntheses } from "../facts";
import { icon } from "../icons";
import { escape, essay, file } from "../layout";
import { copy, embed, figure, type Chapter } from "../parts";

const card = (o: { kind: string; date: string; name: string; quote: string; points: string[]; to: string; count: number }) =>
  `<article class="essay ${o.kind}"><p class="micro">${o.date}</p><h4>${escape(o.name)}</h4><blockquote><p>${escape(o.quote)}</p></blockquote><ul>${o.points.map((p) => `<li>${copy(p)}</li>`).join("")}</ul><footer><a class="more" href="${o.to}">Read the essay${icon("out")}</a><span><b>${o.count}</b> ideas used here</span></footer></article>`;
const pair = `<div class="essays reveal">${card({
  kind: "control",
  date: "June 20, 2024",
  name: "Some Thoughts on AI Alignment: Using AI to Control AI",
  quote: "Fundamentally external to the AI and not controlled by it.",
  points: ["Trained-in guardrails can be trained back out.", "Many small watchers read the big model, down to its activations.", "They vote alone, and it can’t plead."],
  to: essay.control,
  count: essays.control.length,
})}${card({
  kind: "memory",
  date: "April 1, 2025",
  name: "Real-Time Introspective Compression for Transformers",
  quote: "Think of a transformer as a single-player game engine.",
  points: ["A model’s inner state is mostly redundant.", "Made small, it can be saved at every step.", "Saves can be loaded, compared and branched."],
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
  "FS-01": ["Look closer on demand", "Reviewers read a compact copy of the model’s state first, and pay for detail only when the copy can’t settle it."],
  "FS-02": ["Rewind, and remember", "The reviewers can order a rewind to an earlier save. The count of incidents is kept outside, so the model forgets and the operator doesn’t."],
  "FS-03": ["One-way control", "The tools that study and steer a model’s thinking stay out of that model’s hands."],
  "FS-04": ["Rehearse the crime", "Bad behavior is provoked in branches that hold no powers. Every case teaches the watchers what to look for."],
  "FS-05": ["Spot the mask", "When what a model does keeps surprising the state it came from, the surprise adds up until somebody looks."],
  "FS-06": ["Keep what decides", "A summary of the state may lose anything except what would change a safety decision."],
  "FS-07": ["Know who it is", "Known concepts leave a fingerprint in the activations, so swapped weights give themselves away."],
  "FS-08": ["Test the watchers", "Traps go into live work, and the share that slips through grades the agent, the helpers and the controls every week."],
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
  label: "Where it comes from",
  hue: "#a9b8ff",
  art: "idea",
  title: "Two essays that *finish each other*.",
  thesis: "Jeffrey Emanuel wrote one about controlling a powerful model from outside, and one about saving its state like a game. Each has gaps the other one fills. FrankenAlignment is what you get when you build both.",
  facts: [
    [String(ideas.length), "founding ideas"],
    [String(syntheses.length), "mechanisms woven from them"],
  ],
  sections: [
    { id: "essays", eyebrow: "The two essays", title: "Control from outside, and *a way to look in*.", body: pair },
    {
      id: "loom",
      eyebrow: "How they fit",
      title: "Pull a thread, *see what it holds up*.",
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
