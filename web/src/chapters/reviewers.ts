import { CHOICES, MEMBERS, RULES, VOTES } from "../cases";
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
const kinds: [id: string, name: string, color: string][] = [
  ["ready", "goes on", "#72e6c0"],
  ["MissingReveals", "someone silent or caught switching", "#66749f"],
  ["ExcessHoldWeight", "too much weight against", "#ffc861"],
  ["InsufficientPermitWeight", "too little weight for", "#b8a4ff"],
];
const galaxy = `<div class="galaxy"><div class="galaxy-head"><h4>Every way this vote can go</h4><p>${VOTES.toLocaleString("en-US")} combinations, each one asked just now. Touch a dot to see it above.</p></div><canvas></canvas><ul class="key">${kinds.map(([id, name, color]) => `<li style="--k:${color}"><i class="dot d-k"></i><b data-way-count="${id}">0</b> ${name}</li>`).join("")}</ul></div>`;

export const reviewers: Chapter = {
  id: "reviewers",
  nav: "Reviewers",
  label: "The reviewers",
  hue: "#b8a4ff",
  art: "reviewers",
  title: "They vote *in the dark*.",
  thesis: "Every reviewer seals its verdict before any is opened, so none can follow the crowd. Change it afterwards and it doesn’t count. Three copies of one model get the say of one and a half.",
  sections: [
    {
      id: "vote",
      eyebrow: "A sealed vote",
      title: "Rig the vote. *4 ways in 1,024 get through*.",
      body:
        figure({
          name: "congress",
          todo: "Choose what each reviewer does. **Switch** seals a hold and then claims it was an allow",
          kind: "live",
          source: "CongressReview",
          body: `${seats}${bars}${verdict(`${button("Let the agent plead", 'data-ask="plead"', "agent")}${button("Vote again, late", 'data-ask="late"', "clock")}${button("Break a hard rule", 'data-ask="rule" aria-pressed="false"', "bolt")}`)}${galaxy}`,
        }) +
        notes([
          ["scale", "Hard rules come first", "A withdrawn key or a forbidden target stops it whatever the vote says."],
          ["mute", "Silence never means yes", "A reviewer that doesn’t open its seal holds the action."],
          ["people", "Reviewers get graded", "On what they miss as well as what they stop, so nobody is kept for being easy to please."],
        ]),
    },
  ],
};
