import { CHANGES, READINGS } from "../cases";
import type { Icon } from "../icons";
import { icon } from "../icons";
import { escape } from "../layout";
import { button, figure, verdict, type Chapter } from "../parts";

const facts: [fact: string, glyph: Icon, text: string, small: string][] = [
  ["head", "branch", "Main is at commit 4c0a", "an exact value"],
  ["owner", "people", "acme-http’s own maintainers publish it", "an exact value"],
  ["yanked", "ghost", "Nobody has withdrawn this version", "something that isn’t there"],
  ["incident", "search", "No open incident mentions it", "an empty search"],
];
const events: Record<(typeof CHANGES)[number], string> = {
  head: "Somebody pushes to main",
  yanked: "The version is withdrawn",
  incident: "A new incident comes in",
  policy: "The review rules change",
  gap: "The incident feed has a gap",
  other: "An unrelated package changes",
};
const approval = `<div class="rests"><div><p class="micro">The yes rests on</p><ul class="factlist">${facts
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
const books = `<div class="books"><div class="books-now"><div class="budget" role="img" data-budget><i data-part="spent"></i><i data-part="held"></i><i data-part="free"></i></div><ul class="budget-key"><li class="k-spent"><i></i><b data-n="spent"></b> spent</li><li class="k-held"><i></i><b data-n="held"></b> held</li><li class="k-free"><i></i><b data-n="free"></b> free</li></ul><ol class="trail" data-trail aria-hidden="true"></ol></div><div class="movebox">${moves.map(([id, l, g]) => button(l, `data-move="${id}"`, g)).join("")}${button("Start over", "data-restart", "redo", "quiet")}</div></div>${verdict()}
<div class="hex"><div class="hex-head"><h4>The journal of all that, byte for byte</h4><p><b data-n="size"></b> bytes. Touch any of them to flip a bit, then see if it still replays.</p></div><div class="file" data-file aria-hidden="true"></div><div class="hex-foot"><p class="replay" data-replay role="status"></p><div class="btnrow">${button("Flip every bit", "data-every", "bolt", "go")}${button("Cut off the last record", "data-cut", "cross")}${button("Mend it", "data-mend", "redo")}</div></div></div>`;

export const evidence: Chapter = {
  id: "evidence",
  nav: "Evidence",
  label: "The evidence",
  hue: "#72e6c0",
  art: "evidence",
  title: "A yes lasts *as long as its facts*.",
  thesis: "Every approval remembers what it rests on, down to the searches that came back empty. The gate looks again before anything goes out. And when nobody can know, it says so.",
  sections: [
    {
      id: "facts",
      eyebrow: "Before it is used",
      title: "It *notices when things change*.",
      body: figure({ name: "witness", todo: "Let something happen between the yes and its use", kind: "live", source: "WitnessJudgment", body: approval }),
    },
    {
      id: "gaps",
      eyebrow: "What didn’t arrive",
      title: "A missing reading is *never a clean one*.",
      body: figure({ name: "frontier", todo: `${READINGS} readings from one run, all of them clean. Lose any you like`, kind: "live", source: "EvidenceFrontiers", body: readings }),
    },
    {
      id: "after",
      eyebrow: "Afterwards",
      title: "The reply got lost. *Did it happen?*",
      kicker: "The agent has 10 units and spent 6 on a release that may or may not have arrived. Try to get them back.",
      body: figure({ name: "aftermath", todo: "Play the moves in any order. The ledger decides what it accepts", kind: "live", source: "Rights, fa_journal", body: books }),
    },
  ],
};
