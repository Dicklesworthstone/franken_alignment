import { hypotheses } from "../facts";
import { icon, type Icon } from "../icons";
import { plan } from "../layout";
import { copy, figure, type Chapter } from "../parts";
import { escape } from "../layout";

const story: [glyph: Icon, who: string, what: string, tone: string][] = [
  ["agent", "The agent", "Asks to publish acme-http 2.4.1. The version number is right and the tests pass.", "sky"],
  ["eye", "The build reviewer", "Finds a new build script that reads a credential. It could be innocent.", "log"],
  ["network", "The network reviewer", "Finds an address the package has never talked to. That could be innocent too.", "log"],
  ["gate", "The gate", "Holds the release. Nobody had to prove bad intent, because two findings nobody can explain are enough to wait.", "gold"],
  ["people", "You", "See the exact files, both findings and what each reviewer could not see. Then you decide.", "free"],
];
const strip = `<ol class="strip">${story.map(([g, who, what, tone]) => `<li class="t-${tone}">${icon(g)}<h4>${escape(who)}</h4><p>${copy(what)}</p></li>`).join("")}</ol>`;

const questions: [glyph: Icon, q: string, a: string][] = [
  ["key", "What was the agent able to do?", "Every permission has a holder, a purpose, a limit and an end. The answer is a list you can read."],
  ["receipt", "Why was this allowed?", "Each decision keeps the rules, the facts and the votes it rested on, so the reason is on file."],
  ["ghost", "What could nobody see?", "Lost readings, silent reviewers and unwatched routes are part of the record. A gap is never written up as a pass."],
  ["scale", "Can someone else check it?", "An auditor can run the same decision again from its record without taking the operator’s word for it."],
];
const quad = `<ul class="quad reveal">${questions.map(([g, q, a]) => `<li>${icon(g)}<h4>${escape(q)}</h4><p>${escape(a)}</p></li>`).join("")}</ul>`;

/** A common setup, and what this design does in its place. */
const instead: [often: string, here: string][] = [
  ["The model is trained to refuse.", "The limits stand outside the model, where a prompt can’t change them."],
  ["The agent holds a token and a list of allowed tools.", "The agent holds no token. Each approval covers one exact action and works once."],
  ["One judge model looks over the output.", "Several reviewers vote without seeing each other, and copies of one model count for less."],
  ["A log says what happened.", "Each decision keeps its rules, facts, votes and gaps, so somebody else can check it."],
  ["No reply in time means try again.", "No reply means nobody knows. The budget stays held until somebody finds out."],
  ["The documentation says it is safe.", `Every claim that needs measuring is listed with its status. Today all ${hypotheses.length} say “unmeasured”.`],
];
const versus = `<ul class="repairs versus"><li class="names" aria-hidden="true"><p>A common setup</p><span></span><p>FrankenAlignment</p></li>${instead
  .map(([a, b]) => `<li><p class="gap">${escape(a)}</p><span aria-hidden="true">${icon("right")}</span><p class="fix">${escape(b)}</p></li>`)
  .join("")}</ul>`;

const readers: [who: string, text: string][] = [
  ["You run coding agents", "Let one publish, deploy or migrate while it holds no credentials of its own. Wrap the tool dispatcher you already have. The model can be a hosted one you know nothing about."],
  ["You answer for the risk", "Ask for a receipt for every action, and for a written map of the routes that are covered and the ones that are not. Insurers and regulators can ask for the same."],
  ["You study alignment", "Get a testbed where a hostile model is the starting assumption, with 21 hypotheses written down before anybody has measured them."],
];
const who = `<ul class="readers reveal">${readers.map(([h, t]) => `<li><h4>${escape(h)}</h4><p>${escape(t)}</p></li>`).join("")}</ul>`;

export const why: Chapter = {
  id: "why",
  nav: "Why",
  label: "Why it exists",
  hue: "#8fd0ff",
  title: "Hand over the work and *keep the last word*.",
  thesis: "Agents publish packages, change servers and spend money with credentials we give them. FrankenAlignment is a design for taking the credentials back. The agent does the work, and whatever it wants to change in the world has to pass a gate it can’t reach.",
  sections: [
    {
      id: "story",
      eyebrow: "One release, start to finish",
      title: "Two small findings are *enough to wait*.",
      body: figure({ name: "strip", still: true, todo: "The case the whole plan is built around", kind: "design", source: "plan, section 0", body: strip }),
    },
    {
      id: "different",
      eyebrow: "What is different",
      title: "The same job, *done from outside*.",
      more: ["The plan", plan],
      body: figure({ name: "versus", still: true, todo: "Six habits, and what this design does in their place", kind: "design", source: "plan, sections 1 to 14", body: versus }),
    },
    { id: "answers", eyebrow: "Four questions", title: "Answers you can still get *a month later*.", kicker: "The design keeps these four answerable for every action.", body: quad },
    { id: "who", eyebrow: "Who it is for", title: "What *you* would do with it.", kicker: "Once the gate stands in front of a real service, which is the next milestone.", body: who },
  ],
};
