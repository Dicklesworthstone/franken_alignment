/** A budget, one release, a reply that got lost, and the journal that all of it is written to. */
import type { Journal, Rights, Standing } from "../answers";
import { journal, ledger, type Move } from "../cases";
import { $, $$, count, esc, reduced, tell, type Outcome } from "./lib";
import { rules } from "./live";

const NAMES: Record<Move, string> = {
  send: "send release",
  lose: "lose the reply",
  again: "set aside 6 for a second try",
  cancel: "cancel release",
  rewind: "rewind the agent",
  yes: "registry says it arrived",
  no: "registry says it never did",
};
/** Where it starts: the release went out, and the reply never came. */
const START: Move[] = ["send", "lose"];

function describe(move: Move, now: Standing): Outcome {
  const first = now.states["1"];
  const { error } = now;
  if (error === "Limit") {
    const rest = first === "Committed" ? "The first try spent the others." : "The others are held until somebody finds out what became of the first try.";
    return { kind: "bad", word: "Refused", code: error, text: `A second try needs 6 units and only ${now.free} are free. ${rest}` };
  }
  if (error === "Duplicate") return { kind: "bad", word: "Refused", code: error, text: "There has already been a second try." };
  if (error) {
    const why: Partial<Record<Move, string>> = {
      send: first === "Aborted" ? "This release is closed, and its approval with it." : "It has been sent once, and an approval works once.",
      cancel: first === "Aborted" ? "There is nothing left to cancel." : "It has already been sent. Canceling here can’t call it back from there.",
      lose: first === "Unknown" ? "The reply is lost already." : "There is no reply on its way.",
      yes: "The ledger isn’t waiting for an answer about it.",
      no: "The ledger isn’t waiting for an answer about it.",
    };
    return { kind: "bad", word: "Refused", code: error, text: why[move] ?? "The ledger doesn’t accept that now." };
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
        ? { kind: "unknown", word: "Rewound", code: first, text: "The agent has forgotten the release. The ledger hasn’t: 6 units are still held, and the incident count went up." }
        : { kind: "ok", word: "Rewound", code: first, text: `Whatever had not been sent is called off. The incident count is now ${now.incidents}.` };
    case "yes":
      return { kind: "ok", word: "Settled", code: first, text: "It did happen, so its 6 units are spent." };
    case "no":
      return { kind: "ok", word: "Settled", code: first, text: "It never happened, so its 6 units are free again." };
  }
}

export default async function aftermath(root: HTMLElement) {
  const trail = $(root, "[data-trail]");
  const budget = $(root, "[data-budget]");
  const file = $(root, "[data-file]");
  const every = $<HTMLButtonElement>(root, "[data-every]");
  const mend = $<HTMLButtonElement>(root, "[data-mend]");
  const cut = $<HTMLButtonElement>(root, "[data-cut]");
  /** Every move so far, and those of them the ledger accepted, which are the ones the journal keeps. */
  let moves: Move[] = [];
  let kept: Move[] = [];
  /** The bits that somebody flipped, and whether the last record was cut off. */
  let flipped: number[] = [];
  let short = false;
  let sizes: number[] = [];

  /** The file as it lies on the disk, a square for each byte, with the records told apart. */
  async function lay() {
    const now = await rules<Journal>(journal(kept, { flip: flipped, ...(short ? { cut: sizes.at(-2) } : {}) }));
    sizes = now.ends;
    const bytes = now.bytes.match(/../g)!;
    const bad = new Set(flipped.map((b) => Math.floor(b / 8)));
    let from = 0;
    file.innerHTML = now.ends
      .map((end, r) => {
        const cells = bytes.slice(from, end);
        const html = `<span class="rec r${r % 4}" title="${r ? `Record ${r}: ${r === 1 ? "set aside 6" : NAMES[kept[r - 2]!]}` : "Header"}">${cells.map((b, i) => `<i data-at="${from + i}"${bad.has(from + i) ? ' class="bad"' : ""}>${b}</i>`).join("")}</span>`;
        from = end;
        return cells.length ? html : "";
      })
      .join("");
    const { error } = now.replay;
    const verdict = $(root, "[data-replay]");
    verdict.dataset.kind = error ? "bad" : "ok";
    verdict.innerHTML = error
      ? `<b>Refused</b><code>${esc(error)}</code><span>${error === "BehindAnchor" ? "The file ends before the last record that was acknowledged." : error === "Binding" ? "It is not the journal of this run." : "It isn’t replayed from here on, and nothing is guessed."}</span>`
      : `<b>Replays</b><code>${now.replay.sequence} records</code><span>${now.replay.available} units free, as in the ledger above.</span>`;
    $(root, '[data-n="size"]').textContent = count(bytes.length);
    mend.disabled = !flipped.length && !short;
    cut.disabled = short;
  }
  async function show(tellIt = true) {
    const { steps } = await rules<Rights>(ledger(moves));
    const now = steps.at(-1)!;
    kept = moves.filter((_, i) => !steps[i + 1]!.error);
    for (const part of ["free", "held", "spent"] as const) {
      $(root, `[data-n="${part}"]`).textContent = String(now[part]);
      $(root, `[data-part="${part}"]`).style.flexGrow = String(now[part]);
    }
    budget.setAttribute("aria-label", `${now.spent} units spent, ${now.held} held, ${now.free} free`);
    trail.innerHTML = steps
      .map((s, i) => {
        const move = moves[i - 1];
        const word = s.error ?? (move === "again" ? s.states["2"]! : s.states["1"]!);
        const tone = s.error ? "bad" : word === "Unknown" ? "open" : "";
        return `<li><span>${esc(move ? NAMES[move] : "set aside 6 for the release")}</span><code class="${tone}">${esc(word)}</code></li>`;
      })
      .slice(-7)
      .join("");
    const last = moves.at(-1);
    if (tellIt) tell(root, last ? describe(last, now) : { kind: "held", word: "Ready", code: "Reserved", text: "The release is approved, and 6 of the 10 units are set aside for it." });
    flipped = [];
    short = false;
    await lay();
  }

  for (const b of $$(root, "[data-move]"))
    b.addEventListener("click", () => {
      moves = [...moves, b.dataset.move as Move];
      void show();
    });
  $(root, "[data-restart]").addEventListener("click", () => {
    moves = [];
    void show();
  });
  file.addEventListener("click", (e) => {
    const at = (e.target as HTMLElement).dataset.at;
    if (at === undefined) return;
    // The lowest bit of the byte. Touching it again puts it back.
    const bit = Number(at) * 8;
    flipped = flipped.includes(bit) ? flipped.filter((b) => b !== bit) : [...flipped, bit];
    void lay();
  });
  cut.addEventListener("click", () => {
    short = true;
    void lay();
  });
  mend.addEventListener("click", () => {
    flipped = [];
    short = false;
    void lay();
  });
  every.addEventListener("click", async () => {
    every.disabled = true;
    const { every: all } = await rules<Journal>(journal(kept, { every: true }));
    if (!reduced) file.classList.add("sweep");
    setTimeout(
      () => {
        file.classList.remove("sweep");
        every.disabled = false;
        const verdict = $(root, "[data-replay]");
        verdict.dataset.kind = all!.tried === all!.refused ? "ok" : "bad";
        verdict.innerHTML = `<b>${all!.tried === all!.refused ? "All refused" : `${count(all!.tried - all!.refused)} got through`}</b><code>${count(all!.refused)} / ${count(all!.tried)}</code><span>Every bit of the file was flipped once, and each damaged copy was replayed.</span>`;
      },
      reduced ? 0 : 900,
    );
  });
  moves = [...START];
  await show();
}
