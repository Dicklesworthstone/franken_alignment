import { CHOICES, MEMBERS, RULES, VOTES } from "../cases";
import { icon } from "../icons";
import { button, figure, notes, seg, verdict, type Chapter } from "../parts";

const helpers: Record<string, [name: string, reads: string]> = {
  thoughts: ["Thoughts", "its activations"],
  words: ["Words", "what it told others"],
  actions: ["Actions", "what its robots do"],
  contacts: ["Contacts", "whom it talks to"],
  habits: ["Habits", "how it used to act"],
};
/** The essay asks for helpers that are built in different ways. */
const BUILD: Record<string, string> = { A: "Transformer", B: "Mamba", C: "Diffusion" };
const label: Record<(typeof CHOICES)[number], string> = { allow: "Go on", hold: "Stop", silent: "Silent", switch: "Turned" };
const seats = `<ol class="seats">${MEMBERS.map(([id, cohort]) => {
  const [name, reads] = helpers[id]!;
  return `<li data-seat="${id}"><div class="ballot" aria-hidden="true">${icon("seal")}<code data-digest></code></div><h4>${name}<span class="cohort c-${cohort}">${BUILD[cohort]}</span></h4><p>Reads ${reads}</p>${seg(id, `The helper that reads ${reads}`, CHOICES.map((c) => [c, label[c]]))}<p class="worth"><b data-worth></b> <span data-worth-of></span></p></li>`;
}).join("")}</ol>`;
const bars = `<div class="tally"><div class="meter m-free"><p><span>Let it go on</span><b data-permit></b></p><div><i data-bar="permit"></i><em style="left:${(RULES.min_permit / 35) * 100}%"></em></div><small>needs ${RULES.min_permit}, from helpers of ${RULES.min_cohorts} different builds</small></div><div class="meter m-held"><p><span>Stop it</span><b data-hold></b></p><div><i data-bar="hold"></i><em style="left:${(RULES.max_hold / 35) * 100}%"></em></div><small>more than ${RULES.max_hold} is enough</small></div></div>`;
const kinds: [id: string, name: string, color: string][] = [
  ["ready", "it goes on", "#72e6c0"],
  ["MissingReveals", "a helper is silent, or was turned", "#66749f"],
  ["ExcessHoldWeight", "enough of them say stop", "#ffc861"],
  ["InsufficientPermitWeight", "too few stand behind it", "#b8a4ff"],
];
const galaxy = `<div class="galaxy"><div class="galaxy-head"><h4>Every way this vote can go</h4><p>${VOTES.toLocaleString("en-US")} of them, each one asked just now. Touch a dot to see it above.</p></div><canvas aria-hidden="true"></canvas><ul class="key">${kinds.map(([id, name, color]) => `<li style="--k:${color}"><i class="dot d-k"></i><b data-way-count="${id}">0</b> ${name}</li>`).join("")}</ul></div>`;

export const judge: Chapter = {
  id: "judge",
  nav: "Judge",
  label: "Judge it in secret",
  hue: "#b8a4ff",
  art: "reviewers",
  title: "The helpers vote, *and it can’t influence them*.",
  thesis: "Something smarter than its judges would win any argument with them, so it doesn’t get one. The helpers see what it thought, said and did, and it can’t say a word to them. Each one seals its vote before any is opened. Helpers that are built alike share a limit on how much they count.",
  sections: [
    {
      id: "vote",
      eyebrow: "A congress of helpers",
      title: "Decide how each helper votes, *and see what comes out*.",
      body:
        figure({
          name: "congress",
          todo: "Choose what each helper does. **Turned** means the AI got to it: it sealed a stop, and now it says “go on”",
          kind: "live",
          source: "CongressReview",
          body: `${seats}${bars}${verdict(`${button("Let the AI plead", 'data-ask="plead"', "agent")}${button("Vote again, late", 'data-ask="late"', "clock")}${button("Break a hard rule", 'data-ask="rule" aria-pressed="false"', "bolt")}`)}${galaxy}`,
        }) +
        notes([
          ["redo", "The lineup keeps changing", "Helpers rotate, so there is never one judge whose weak spots it can learn."],
          ["scale", "Good calls earn weight, up to a limit", "A helper counts for more when it catches things early and seldom cries wolf. None ever counts for enough to be worth turning."],
          ["mute", "Silence never means yes", "A helper that doesn’t open its seal stops the AI."],
        ]),
    },
  ],
};
