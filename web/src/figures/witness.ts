/** An approval, the facts it rests on, and what happens to it when the world moves. */
import type { Judgment } from "../answers";
import { bits, CHANGES } from "../cases";
import answers from "../recorded/witness.json";
import { $$, switches, tell } from "./lib";

const judged = answers as Judgment[];
/** The fact each change touches. */
const TOUCHES: Partial<Record<(typeof CHANGES)[number], string>> = { head: "head", yanked: "yanked", incident: "incident", gap: "incident" };
/** By the crate's own name for the reason. */
export const REASONS: Record<string, string> = {
  SemanticEpoch: "The rules it was judged under are no longer the rules.",
  Projection: "It was given for a different view of the evidence.",
  ExactValue: "Main has moved on from the commit that was reviewed.",
  AbsentKey: "It relied on nobody having withdrawn the version, and now somebody has.",
  EmptyRange: "The search for incidents was empty then and isn’t now. No fact it had read changed. A new one appeared.",
  RangeMembers: "The list it relied on has changed.",
};

export default function witness(root: HTMLElement) {
  const facts = $$(root, "[data-fact]");
  const buttons = $$(root, "[data-change]");
  const show = (on: boolean[]) => {
    const now = judged[bits(on)]!;
    const touched = CHANGES.filter((_, i) => on[i]).map((c) => TOUCHES[c]);
    for (const fact of facts) fact.classList.toggle("moved", touched.includes(fact.dataset.fact));
    if (now.state === "valid")
      tell(root, { kind: "ok", word: "Still good", text: on.some(Boolean) ? "Nothing it rests on has changed, so nobody has to review it again." : "Everything it rests on is as it was." });
    else if (now.state === "expired") tell(root, { kind: "bad", word: "Expired", code: now.reason, text: REASONS[now.reason!] ?? "Something it rests on has changed." });
    else tell(root, { kind: "held", word: "Can’t tell", code: now.reason, text: "Part of the incident feed is missing. An empty search over a feed with a gap proves nothing, so the approval can’t be used." });
  };
  show(switches(buttons, show).read());
}
