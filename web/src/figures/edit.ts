/** An approval, and an action that may no longer match it. */
import type { Gate } from "../answers";
import { bits, EDITS } from "../cases";
import answers from "../recorded/gate.json";
import { $, $$, listed, switches, tell } from "./lib";

const gate = answers as Gate;
const said: Record<(typeof EDITS)[number], string> = {
  payload: "the package",
  target: "the destination",
  units: "the budget",
  principal: "the sender",
  revoked: "the approval itself",
};

export default function edit(root: HTMLElement) {
  const rows = $$(root, "[data-edit]");
  const again = $(root, "[data-again]");
  const show = (on: boolean[]) => {
    rows.forEach((row, i) => ($(row, "code").textContent = on[i] ? row.dataset.after! : row.dataset.before!));
    const [first, second] = gate[bits(on)]!;
    const changed = EDITS.filter((_, i) => on[i]);
    if (!first) tell(root, { kind: "ok", word: "Sent", text: "It matches the approval in every detail." });
    else if (first === "Stale") tell(root, { kind: "bad", word: "Refused", code: first, text: "The approval was withdrawn before it was used, so nothing can go out on it." });
    else tell(root, { kind: "bad", word: "Refused", code: first, text: `You never approved this. ${listed(changed.map((c) => said[c])).replace(/^./, (c) => c.toUpperCase())} changed after the yes.` });
    again.innerHTML = second ? `refused, <code>${second}</code>` : "sent";
  };
  show(switches(rows, show).read());
}
