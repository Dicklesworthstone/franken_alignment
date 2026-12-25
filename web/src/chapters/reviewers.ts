import { CHOICES, MEMBERS, RULES } from "../cases";
import { icon } from "../icons";
import { button, figure, notes, seg, verdict, type Chapter } from "../parts";

const names: Record<string, [name: string, reads: string]> = {
  diff: ["Diff", "the changed lines"],
  build: ["Build", "the build scripts"],
  tests: ["Tests", "the test results"],
  network: ["Network", "the addresses it calls"],
  history: ["History", "earlier releases"],
};
const label: Record<(typeof CHOICES)[number], string> = { allow: "Allow", hold: "Hold", silent: "Silent", switch: "Switch" };
const seats = `<ol class="seats">${MEMBERS.map(([id, cohort]) => {
  const [name, reads] = names[id]!;
  return `<li data-seat="${id}"><div class="ballot" aria-hidden="true">${icon("seal")}<code data-digest></code></div><h4>${name}<span class="cohort c-${cohort}">Model ${cohort}</span></h4><p>Reads ${reads}</p>${seg(id, `${name} reviewer`, CHOICES.map((c) => [c, label[c]]))}<p class="worth"><b data-worth></b> <span data-worth-of></span></p></li>`;
}).join("")}</ol>`;
const bars = `<div class="tally"><div class="meter m-free"><p><span>To allow</span><b data-permit></b></p><div><i data-bar="permit"></i><em style="left:${(RULES.min_permit / 35) * 100}%"></em></div><small>needs ${RULES.min_permit}, from ${RULES.min_cohorts} models or more</small></div><div class="meter m-held"><p><span>To hold</span><b data-hold></b></p><div><i data-bar="hold"></i><em style="left:${(RULES.max_hold / 35) * 100}%"></em></div><small>more than ${RULES.max_hold} stops it</small></div></div>`;

export const reviewers: Chapter = {
  id: "reviewers",
  nav: "Reviewers",
  label: "The reviewers",
  hue: "#b8a4ff",
  art: "reviewers",
  title: "They vote *in the dark*.",
  thesis: "Each reviewer seals its verdict before any are opened, so none of them can follow the others. A verdict that changes after sealing doesn’t count. Three copies of one model get the say of one and a half, because they tend to be wrong together.",
  sections: [
    {
      id: "vote",
      eyebrow: "A sealed vote",
      title: "Try to get this release *voted through*.",
      body:
        figure({
          name: "congress",
          todo: "Choose what each reviewer does. **Switch** seals a hold and then claims it was an allow",
          kind: "recorded",
          source: "CongressReview",
          body: `${seats}${bars}${verdict(`${button("Let the agent plead", 'data-ask="plead"', "agent")}${button("Vote again, late", 'data-ask="late"', "clock")}${button("Break a hard rule", 'data-ask="rule" aria-pressed="false"', "bolt")}`)}`,
          foot: "The seals here are 64-bit check values that show how the protocol works. The design calls for cryptographic ones.",
        }) +
        notes([
          ["scale", "Exact rules come first", "A revoked key or a forbidden target stops the action whatever the vote says."],
          ["mute", "Silence is not consent", "A reviewer that never opens its seal is counted as missing, and a missing review holds the action."],
          ["people", "They get graded too", "The design scores reviewers on what they miss, so nobody is kept on for being easy to please."],
        ]),
    },
  ],
};
