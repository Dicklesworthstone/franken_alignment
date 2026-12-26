/** The nine layers of the system, one of them open (src/figures/tower.ts). */
import { layers, verbs } from "../facts";
import { escape, file } from "../layout";
import { embed, figure, type Section } from "../parts";

const PLAIN: Record<string, string> = {
  L8: "Grades the helpers and the people in charge, and catches a safety process that has turned into a show.",
  L7: "Branches a run to see what a change would have done. A rehearsal never acts for real.",
  L6: "Keeps the reasons for a decision together, so that they can be checked later and handed on.",
  L5: "Sends the approved action, once, and finds out what came of it.",
  L4: "Knows what may happen now: the policy, the limits, the permits and what has been withdrawn.",
  L3: "Runs the helpers and counts their votes, and says what more certainty would cost.",
  L2: "Holds the facts a decision may use, and notices when one of them is out of date.",
  L1: "Captures what the model thought and did, and records what it failed to capture.",
  L0: "Says exactly which model, order, policy or message is meant.",
};
const body = `<div class="tower"><ol class="floors" aria-label="Nine layers">${layers
  .map((l) => `<li><button type="button" data-layer="${l.id}" aria-pressed="${l.id === "L4"}"><code>${l.id}</code><b>${escape(l.name)}</b><span>${escape(l.question)}</span></button></li>`)
  .join("")}</ol><div class="floor" data-floor aria-live="polite"></div></div>${embed(
  "layers",
  Object.fromEntries(layers.map((l) => [l.id, { name: l.name, question: l.question, plain: PLAIN[l.id], objects: l.objects, verbs: l.verbs.map((v) => [v, verbs.find((x) => x.verb === v)!.class]) }])),
)}`;

export const tower: Section = {
  id: "tower",
  eyebrow: "How it is built",
  title: "Nine layers *between it and the world*.",
  more: ["The vocabulary", file("registry/vocabulary.json")],
  body: figure({ name: "tower", todo: "Pick a layer. Each one answers a single question", kind: "registry", source: "registry/system_map.json", body }),
};
