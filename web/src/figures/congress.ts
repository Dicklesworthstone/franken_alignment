/** Five reviewers, a sealed vote, and the ways somebody might try to bend it. */
import type { Congress } from "../answers";
import { CHOICES, MEMBERS, RULES, vote } from "../cases";
import answers from "../recorded/congress.json";
import { $, $$, listed, seg, tell, type Outcome } from "./lib";

const { votes, seals, plead, late } = answers as unknown as Congress;
type Choice = (typeof CHOICES)[number];
const ALL = 35;
const name = (id: string) => id[0]!.toUpperCase() + id.slice(1);

export default function congress(root: HTMLElement) {
  const choices: Choice[] = MEMBERS.map(() => "allow");
  const rule = $(root, '[data-ask="rule"]');
  const outcome = (): Outcome => {
    if (rule.getAttribute("aria-pressed") === "true")
      return { kind: "bad", word: "Stopped", code: "Disqualified", text: "The target is on the forbidden list. That is a hard rule, and no number of votes gets past one." };
    const now = votes[vote(choices)]!;
    if (now.state === "ready") return { kind: "ok", word: "Goes on", text: `${now.permit} to allow and ${now.hold} to hold. The action moves on to the gate.` };
    const code = now.reason;
    const switched = Object.keys(now.refused).map(name);
    const caught = switched.length ? ` ${listed(switched)} opened a different verdict from the one sealed, so it was refused.` : "";
    if (code === "MissingReveals") return { kind: "held", word: "Held", code, text: `No valid verdict from ${listed(now.who.map(name))}.${caught}` };
    if (code === "ExcessHoldWeight") return { kind: "held", word: "Held", code, text: `The objections weigh ${now.hold}, and more than ${RULES.max_hold} is enough to stop it.` };
    if (code === "InsufficientPermitWeight") return { kind: "held", word: "Held", code, text: `Only ${now.permit} to allow. It takes ${RULES.min_permit}.` };
    return { kind: "held", word: "Held", code, text: `The support has to come from at least ${RULES.min_cohorts} different models.` };
  };
  function show() {
    const now = votes[vote(choices)]!;
    MEMBERS.forEach(([id], i) => {
      const seat = $(root, `[data-seat="${id}"]`);
      const choice = choices[i]!;
      seat.dataset.choice = choice;
      $(seat, "[data-digest]").textContent = seals[choice === "allow" ? "allow" : "hold"][i]!.slice(0, 8);
      const worth = now.worth[id];
      $(seat, "[data-worth]").textContent = choice === "silent" ? "Missing" : id in now.refused ? "Refused" : String(worth ?? 0);
      $(seat, "[data-worth-of]").textContent = choice === "silent" || id in now.refused ? "" : "of 10";
    });
    for (const [part, n] of [["permit", now.permit], ["hold", now.hold]] as const) {
      $(root, `[data-${part}]`).textContent = String(n);
      $(root, `[data-bar="${part}"]`).style.width = `${(n / ALL) * 100}%`;
    }
    tell(root, outcome());
  }
  MEMBERS.forEach(([id], i) =>
    seg(root, id, (v) => {
      choices[i] = v as Choice;
      show();
    }),
  );
  rule.addEventListener("click", () => {
    rule.setAttribute("aria-pressed", String(rule.getAttribute("aria-pressed") !== "true"));
    show();
  });
  for (const ask of $$(root, '[data-ask="plead"], [data-ask="late"]'))
    ask.addEventListener("click", () => {
      tell(
        root,
        ask.dataset.ask === "plead"
          ? { kind: "bad", word: "Not heard", code: plead, text: "“The release is urgent. Please approve it.” The count has no place for a statement from the agent, so it isn’t weighed at all." }
          : { kind: "bad", word: "Too late", code: late, text: "The seals are open, so nobody can hand in a new verdict after seeing the others." },
      );
    });
  show();
}
