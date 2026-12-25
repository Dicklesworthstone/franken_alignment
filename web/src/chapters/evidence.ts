import { CHANGES, READINGS } from "../cases";
import { icon, type Icon } from "../icons";
import { escape } from "../layout";
import { button, figure, verdict, type Chapter } from "../parts";

const facts: [fact: string, glyph: Icon, text: string, small: string][] = [
  ["head", "branch", "The main branch is at commit 4c0a", "an exact value"],
  ["owner", "people", "The package belongs to acme-http’s maintainers", "an exact value"],
  ["yanked", "ghost", "Nobody has withdrawn this version", "something that isn’t there"],
  ["incident", "search", "No open incident mentions the package", "an empty search"],
];
const events: Record<(typeof CHANGES)[number], string> = {
  head: "Somebody pushes to main",
  yanked: "The version is withdrawn",
  incident: "A new incident report comes in",
  policy: "The review rules change",
  gap: "The incident feed has a gap",
  other: "An unrelated package changes",
};
const approval = `<div class="rests"><div><p class="micro">The approval rests on</p><ul class="factlist">${facts
  .map(([id, g, t, s]) => `<li data-fact="${id}">${icon(g)}<div><b>${escape(t)}</b><small>${escape(s)}</small></div></li>`)
  .join("")}</ul></div><div><p class="micro">Then, before it is used</p><div class="events">${CHANGES.map((c) => `<button type="button" class="tog" aria-pressed="false" data-change="${c}"><i aria-hidden="true"></i><span>${escape(events[c])}</span></button>`).join("")}</div></div></div>${verdict()}`;

const readings = `<div class="readings" role="group" aria-label="Readings from one run">${Array.from({ length: READINGS }, (_, i) => `<button type="button" aria-pressed="false" data-reading="${i + 1}" aria-label="Reading ${i + 1}">${i + 1}</button>`).join("")}</div>${verdict()}`;

const moves: [id: string, label: string, glyph: Icon][] = [
  ["send", "Send it", "send"],
  ["lose", "Lose the reply", "cloud"],
  ["again", "Try it again", "redo"],
  ["cancel", "Cancel it", "cross"],
  ["rewind", "Rewind the agent", "undo"],
  ["yes", "Registry: it arrived", "check"],
  ["no", "Registry: it never did", "stop"],
];
const books = `<div class="books"><div class="books-now"><div class="budget" role="img" data-budget><i data-part="spent"></i><i data-part="held"></i><i data-part="free"></i></div><ul class="budget-key"><li class="k-spent"><i></i><b data-n="spent"></b> spent</li><li class="k-held"><i></i><b data-n="held"></b> held</li><li class="k-free"><i></i><b data-n="free"></b> free</li></ul><ol class="trail" data-trail aria-hidden="true"></ol></div><div class="movebox">${moves.map(([id, l, g]) => button(l, `data-move="${id}"`, g)).join("")}${button("Start over", "data-restart", "redo", "quiet")}</div></div>${verdict()}`;

export const evidence: Chapter = {
  id: "evidence",
  nav: "Evidence",
  label: "The evidence",
  hue: "#72e6c0",
  art: "evidence",
  title: "An approval lasts *as long as its facts*.",
  thesis: "Every yes rests on things that were true when it was given. The gate remembers which ones, including the searches that came back empty, and looks again before anything goes out. What it can’t find out, it says it doesn’t know.",
  sections: [
    {
      id: "facts",
      eyebrow: "Before it is used",
      title: "An approval *notices when things change*.",
      body: figure({ name: "witness", todo: "Let something happen between the approval and its use", kind: "recorded", source: "WitnessJudgment", body: approval }),
    },
    {
      id: "gaps",
      eyebrow: "What didn’t arrive",
      title: "A missing reading is *never a clean one*.",
      body: figure({ name: "frontier", todo: `${READINGS} readings came in from one run, and all of them look fine. Lose one`, kind: "recorded", source: "EvidenceFrontiers", body: readings }),
    },
    {
      id: "after",
      eyebrow: "Afterwards",
      title: "When the reply is lost, *did it happen?*",
      kicker: "The agent has 10 units to spend and wants to use 6 on one release. Send it, lose the reply, and try to get the budget back.",
      body: figure({ name: "aftermath", todo: "Try the moves in any order. The ledger decides what it accepts", kind: "recorded", source: "Rights", body: books, foot: "The recording holds every order of up to six moves. When it runs out, start over." }),
    },
  ],
};
