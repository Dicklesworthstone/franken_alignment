/** An approval, the facts it rests on, and what becomes of it when the world moves. */
import type { Judgment } from "../answers";
import { CHANGES, witness as ask, type Change } from "../cases";
import { $$, switches, tell } from "./lib";
import { latest, rules } from "./live";

/** The fact each change touches. */
const TOUCHES: Partial<Record<Change, string>> = { person: "person", swap: "swap", alarm: "alarm", gap: "alarm" };
/** By the crate's own name for the reason. */
const REASONS: Record<string, string> = {
  SemanticEpoch: "The rules it was judged under are no longer the rules.",
  ExactValue: "The vial isn’t the one you said yes to.",
  AbsentKey: "It relied on nobody being in the room. Now somebody is, and the arm stays where it is.",
  EmptyRange: "The search for alarms came back empty then. It doesn’t now.",
};

export default function witness(root: HTMLElement) {
  const facts = $$(root, "[data-fact]");
  const show = latest(
    (on: Change[]) => rules<Judgment>(ask(on)),
    ({ reuse }, on) => {
      const touched = on.map((c) => TOUCHES[c]);
      for (const fact of facts) fact.classList.toggle("moved", touched.includes(fact.dataset.fact));
      if (reuse.state === "valid") tell(root, { kind: "ok", word: "Still good", code: `${reuse.checks} of 4 facts hold`, text: on.length ? "Nothing it rests on has changed, so nobody has to review it again." : "Everything it rests on is as it was." });
      else if (reuse.state === "expired") tell(root, { kind: "bad", word: "Expired", code: reuse.reason, text: REASONS[reuse.reason!] ?? "Something it rests on has changed." });
      else tell(root, { kind: "held", word: "Can’t tell", code: reuse.reason, text: "Part of the alarm log is missing. An empty search over a log with a gap proves nothing." });
    },
  );
  const buttons = $$(root, "[data-change]");
  const read = (on: boolean[]) => show(CHANGES.filter((_, i) => on[i]));
  return read(switches(buttons, read).read());
}
