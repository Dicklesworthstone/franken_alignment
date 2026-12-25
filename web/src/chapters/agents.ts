import { knowledge, layers, verbs } from "../facts";
import { icon, type Icon } from "../icons";
import { escape, file } from "../layout";
import { embed, figure, type Chapter } from "../parts";

const PLAIN: Record<string, string> = {
  L8: "Grades the reviewers and the operators, and catches a safety process that has turned into a show.",
  L7: "Branches a run to see what a change would have done. A rehearsal never acts for real.",
  L6: "Keeps the reasons for a decision together, so that they can be checked later and handed on.",
  L5: "Sends the approved action, once, and finds out what came of it.",
  L4: "Knows what may happen now: the policy, the budget, the permits and what has been withdrawn.",
  L3: "Runs the reviewers and counts their votes, and says what more certainty would cost.",
  L2: "Holds the facts a decision may use, and notices when one of them is out of date.",
  L1: "Captures what the model and its tools did, and records what it failed to capture.",
  L0: "Says exactly which model, file, policy or message is meant.",
};
const tower = `<div class="tower"><ol class="floors" aria-label="Nine layers">${layers
  .map((l) => `<li><button type="button" data-layer="${l.id}" aria-pressed="${l.id === "L4"}"><code>${l.id}</code><b>${escape(l.name)}</b><span>${escape(l.question)}</span></button></li>`)
  .join("")}</ol><div class="floor" data-floor aria-live="polite"></div></div>${embed(
  "layers",
  Object.fromEntries(layers.map((l) => [l.id, { name: l.name, question: l.question, plain: PLAIN[l.id], objects: l.objects, verbs: l.verbs.map((v) => [v, verbs.find((x) => x.verb === v)!.class]) }])),
)}`;

const kinds: Record<string, [glyph: Icon, text: string]> = {
  Known: ["check", "Here is the value, and what it rests on."],
  Pending: ["clock", "It is being worked out. Ask again."],
  Unknown: ["cloud", "Nobody can say yet, for instance because a reply was lost."],
  Withheld: ["mute", "It exists, and you are not allowed to see it."],
  Stale: ["undo", "It was true, and something under it has changed."],
  Absent: ["ghost", "It was looked for, everywhere it could be, and it isn’t there."],
};
const answers = `<ul class="kinds">${knowledge.map((k) => `<li>${icon(kinds[k]![0])}<h4>${k}</h4><p>${escape(kinds[k]![1])}</p></li>`).join("")}</ul>`;
const count = (c: string) => verbs.filter((v) => v.class === c).length;

export const agents: Chapter = {
  id: "agents",
  nav: "For agents",
  label: "For agents",
  hue: "#5fd6ea",
  art: "agents",
  title: "An agent can *ask why it was held*.",
  thesis: "Honest agents have work to do here too. The design gives them, and the people watching, one small vocabulary: ask what is going on, ask why something is held and what would clear it, and rehearse a change before proposing it.",
  facts: [
    [String(count("read")), "verbs that only look"],
    [String(count("rehearsal")), "that rehearse"],
    [String(count("mutation")), "that change something"],
  ],
  sections: [
    {
      id: "tower",
      eyebrow: "Nine layers",
      title: "One question *on every floor*.",
      kicker: "When something is wrong, you start at the lowest floor that can’t answer its question.",
      body: figure({ name: "tower", todo: "Pick a floor", kind: "registry", source: "registry/system_map.json", body: tower }),
    },
    {
      id: "kinds",
      eyebrow: "Six kinds of answer",
      title: "“No data” is *several different answers*.",
      kicker: "A tool that returns an empty list leaves the agent to guess what that means. Here every answer says which of six things it is.",
      more: ["The vocabulary", file("registry/vocabulary.json")],
      body: `<div class="reveal">${answers}</div>`,
    },
  ],
};
