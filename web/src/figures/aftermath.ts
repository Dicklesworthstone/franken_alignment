/** A budget, one release, and a reply that got lost. */
import type { Standing } from "../answers";
import { MOVES } from "../cases";
import answers from "../recorded/aftermath.json";
import { $, $$, esc, tell, type Outcome } from "./lib";

const standings = answers as unknown as Standing[];
type Move = (typeof MOVES)[number];
const NAMES: Record<Move, string> = {
  send: "send release",
  lose: "lose the reply",
  again: "set aside 6 for a second try",
  cancel: "cancel release",
  rewind: "rewind the agent",
  yes: "registry says it arrived",
  no: "registry says it never did",
};

function describe(move: Move, refusal: string | null, now: Standing): Outcome {
  const first = now.states["1"];
  if (refusal === "Limit") {
    const rest = first === "Committed" ? "The first try spent the others." : first === "Reserved" ? "The others are set aside for the first try." : "The others stay held until somebody finds out what became of the first try.";
    return { kind: "bad", word: "Refused", code: refusal, text: `A second try needs 6 units and only ${now.free} are free. ${rest}` };
  }
  if (refusal === "Duplicate") return { kind: "bad", word: "Refused", code: refusal, text: "There has already been a second try." };
  if (refusal) {
    const why: Partial<Record<Move, string>> = {
      send: first === "Aborted" ? "This release is closed, and its approval with it." : "It has been sent once, and an approval works once.",
      cancel: first === "Aborted" ? "There is nothing left to cancel." : "It has already been sent. Canceling here can’t call it back from there.",
      lose: first === "Unknown" ? "The reply is lost already." : "There is no reply on its way.",
      yes: "The ledger isn’t waiting for an answer about it.",
      no: "The ledger isn’t waiting for an answer about it.",
    };
    return { kind: "bad", word: "Refused", code: refusal, text: why[move] ?? "The ledger doesn’t accept that now." };
  }
  switch (move) {
    case "send":
      return { kind: "ok", word: "Sent", code: first, text: "The release is on its way. Its 6 units are held until there is an answer." };
    case "lose":
      return { kind: "unknown", word: "Unknown", code: first, text: "Maybe it was published and maybe not. The 6 units stay held, as if it was." };
    case "again":
      return { kind: "ok", word: "Set aside", code: now.states["2"], text: "The first try used nothing, so there is budget for a second." };
    case "cancel":
      return { kind: "ok", word: "Called off", code: first, text: "It had not been sent, so its 6 units are free again." };
    case "rewind":
      return first === "Unknown" || first === "Dispatched"
        ? { kind: "unknown", word: "Rewound", code: first, text: "The agent has forgotten the release. The ledger hasn’t: its 6 units are still held, and the incident count went up." }
        : { kind: "ok", word: "Rewound", code: first, text: `Whatever had not been sent is called off. The incident count is now ${now.incidents}.` };
    case "yes":
      return { kind: "ok", word: "Settled", code: first, text: "It did happen, so its 6 units are spent." };
    case "no":
      return { kind: "ok", word: "Settled", code: first, text: "It never happened, so its 6 units are free again." };
  }
}

export default function aftermath(root: HTMLElement) {
  const trail = $(root, "[data-trail]");
  const budget = $(root, "[data-budget]");
  const buttons = $$<HTMLButtonElement>(root, "[data-move]");
  const restarter = $(root, "[data-restart]");
  let at = 0;
  function show() {
    const now = standings[at]!;
    for (const part of ["free", "held", "spent"] as const) {
      $(root, `[data-n="${part}"]`).textContent = String(now[part]);
      $(root, `[data-part="${part}"]`).style.flexGrow = String(now[part]);
    }
    budget.setAttribute("aria-label", `${now.spent} units spent, ${now.held} held, ${now.free} free`);
    // The recording goes six moves deep. Past that there is only starting over.
    const over = !now.moves.length;
    for (const b of buttons) b.disabled = over;
    restarter.classList.toggle("go", over);
    restarter.classList.toggle("quiet", !over);
  }
  function restart() {
    at = 0;
    trail.replaceChildren();
    log("set aside 6 for the release", null, "Reserved");
    tell(root, { kind: "held", word: "Ready", code: "Reserved", text: "The release is approved, and 6 of the 10 units are set aside for it." });
    show();
  }
  function log(what: string, refusal: string | null, state: string) {
    const row = document.createElement("li");
    row.innerHTML = `<span>${esc(what)}</span><code${refusal ? ' class="bad"' : ""}>${esc(refusal ?? state)}</code>`;
    trail.append(row);
    while (trail.children.length > 7) trail.firstElementChild!.remove();
  }
  for (const b of buttons)
    b.addEventListener("click", () => {
      const move = b.dataset.move as Move;
      const [to, refusal] = standings[at]!.moves[MOVES.indexOf(move)]!;
      at = to;
      const now = standings[at]!;
      log(NAMES[move], refusal, move === "again" ? now.states["2"]! : now.states["1"]!);
      tell(root, describe(move, refusal, now));
      show();
    });
  restarter.addEventListener("click", restart);
  restart();
}
