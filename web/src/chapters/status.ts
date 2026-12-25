import { gateRun, hypotheses, invariants, recorded, tests, threats } from "../facts";
import { icon, type Icon } from "../icons";
import { escape, file, repo } from "../layout";
import { copy, figure, type Chapter } from "../parts";

const n = (v: number) => v.toLocaleString("en-US");
type Item = [glyph: Icon, what: string, how: string];
const boards: [kind: string, glyph: Icon, title: string, sub: string, items: Item[]][] = [
  [
    "run",
    "play",
    "Runs today",
    "Reference code in Rust",
    [
      ["key", "Exact, single-use approvals and their budget", "In one process, in memory"],
      ["seal", "Sealed votes with caps for copies of one model", "Results you can work out by hand"],
      ["network", "The route map and its cheapest set of gates", "For the map you give it"],
      ["chip", "A small Llama-style model with saves and probes", "Tried on tiny test models"],
    ],
  ],
  [
    "try",
    "terminal",
    "Runs as one example",
    "A release from proposal to journal",
    [
      ["agent", "An agent proposes an exact package", "In a process of its own"],
      ["people", "Separate helpers review it and a person types the yes", "Over a private socket, on Linux"],
      ["receipt", "It lands in a local journal", "No real registry is involved"],
      ["undo", "A crash in the middle never sends it twice", "What is uncertain stays marked unknown"],
    ],
  ],
  [
    "next",
    "clock",
    "Not built yet",
    "What it takes to rely on it",
    [
      ["gate", "A gate in front of a real service", "Milestone G1"],
      ["eye", "Reviewers trained and tested on real attacks", "Milestone G2"],
      ["wave", "Readings from a full-size model", "Milestone G3"],
      ["scale", `Results for any of the ${hypotheses.length} hypotheses`, "From milestone G4"],
    ],
  ],
];
const today = `<div class="board reveal">${boards
  .map(
    ([kind, g, h, sub, items]) =>
      `<section class="b-${kind}"><header>${icon(g)}<div><h4>${h}</h4><p>${sub}</p></div></header><ul>${items.map(([i, what, how]) => `<li>${icon(i)}<div><b>${escape(what)}</b><span>${escape(how)}</span></div></li>`).join("")}</ul></section>`,
  )
  .join("")}</div>`;

const gates: [id: string, name: string, text: string][] = [
  ["G0", "Contracts", "The threat model, the rules and the vocabulary are frozen, and the reference checks run."],
  ["G1", "One real action", "A gate in front of one real service. An agent that ignores the software still can’t get around it."],
  ["G2", "Reviewers", "Isolated reviewers and sealed votes, attacked on purpose. Losing one can’t open the gate."],
  ["G3", "One real model", "Its activations are captured, saved and loaded again for real."],
  ["G4", "Measurements", "The hypotheses are tested on fixed data. What fails gets published too."],
  ["G5", "Fleets", "Many agents, shared limits, and one stop that reaches all of them."],
  ["G6", "Release", "Independent attackers have had their turn, and the remaining risks are written down."],
];
const track = `<ol class="track-gates">${gates
  .map(([id, name, text], i) => `<li${i ? "" : ' class="on"'}><b>${id}</b><div><h4>${name}</h4><p class="tasks">${i ? "not started" : "in progress"}</p><p>${escape(text)}</p></div></li>`)
  .join("")}</ol>`;

const faq: [q: string, a: string][] = [
  ["Can I put it in front of my agent today?", `Not in production. What runs today is a reference implementation and one worked example on Linux. The first gate in front of a real service is milestone G1. [The status file](${file("IMPLEMENTATION_STATUS.md")}) says exactly what has run.`],
  ["Does it need the model’s weights?", "No. The gate works on tool calls, so the model can be a hosted one. Reading activations is extra evidence for models you run yourself."],
  ["Does it make a model safe?", `No. It limits what a model can do to the outside world, on the routes you put behind it. The [threat model](${file("docs/THREAT_MODEL.md")}) lists ${threats} attacks and what is left over after each defense.`],
  ["What if the reviewers are wrong?", "They will be, sometimes. They can only hold an action or let it go on to the next check. Exact rules run first and can’t be outvoted. How often reviewers miss something is one of the questions the project has set up to measure."],
  ["Are the demos on this page real?", `The answers are. We put all ${n(recorded.questions)} questions these figures can ask to the reference crate at commit [${recorded.commit.slice(0, 8)}](${repo}/tree/${recorded.commit}) and saved what it said. Your browser looks them up. The release and the reviewers in the figures are made up.`],
  ["Is any of this new?", `Permission checks, sealed votes, model ensembles, probes and cache compression all existed. What the essays and this project add is the way they are put together. [The record of related work](${file("docs/RELATED_WORK.md")}) gives the dates.`],
  ["What’s the license?", `MIT with a rider that grants no rights to OpenAI or Anthropic. The [full text](${file("LICENSE")}) is in the repository.`],
  ["How can I help?", `Try to break it. The most useful thing you can send is a route, a race or a wording that gets past one of the ${invariants.length} rules, as [an issue](${repo}/issues). Pull requests from outside are read as suggestions and not merged.`],
];
const questions = `<div class="faq reveal">${faq.map(([q, a]) => `<details><summary>${escape(q)}</summary><p>${copy(a)}</p></details>`).join("")}</div>`;

export const status: Chapter = {
  id: "status",
  nav: "Status",
  label: "Where it stands",
  hue: "#ffa57c",
  art: "status",
  title: "What runs today, and *what is missing*.",
  thesis: "The rules exist as tested reference code. The production gate does not exist yet, and none of the hypotheses has been measured. This page tries to say which is which.",
  facts: [
    [String(gateRun.passed), `tests passed in the last full check, ${gateRun.date}`],
    [n(tests), "tests written so far"],
    [`0 of ${gates.length}`, "milestones finished"],
  ],
  sections: [
    { id: "today", eyebrow: "Today", title: "Three lists, *kept apart*.", more: ["Every run on record", file("IMPLEMENTATION_STATUS.md")], body: today },
    {
      id: "gates",
      eyebrow: "Seven milestones",
      title: "Each one ends with *something shown*.",
      body: figure({ name: "gates", still: true, todo: "What has to be true before the next one starts", kind: "registry", source: "plan, section 21", body: track }),
    },
    { id: "questions", eyebrow: "Questions", title: "Fair *questions*.", body: questions },
  ],
};
