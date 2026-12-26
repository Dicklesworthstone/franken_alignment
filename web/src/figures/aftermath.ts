/** A limit on moves, one order, a camera that went dark, and the record that all of it is written to. */
import type { Journal, Rights, Standing } from "../answers";
import { journal, ledger, type Move } from "../cases";
import { $, $$, count, esc, reduced, tell, type Outcome } from "./lib";
import { latest, rules } from "./live";

const NAMES: Record<Move, string> = {
  send: "send the order",
  lose: "lose the camera",
  again: "set aside 6 to order it again",
  cancel: "call it off",
  rewind: "rewind the AI",
  yes: "the lab says it moved",
  no: "the lab says it never did",
};
/** Where it starts: the order went out, and then the camera went dark. */
const START: Move[] = ["send", "lose"];

function describe(move: Move, now: Standing): Outcome {
  const first = now.states["1"];
  const { error } = now;
  if (error === "Limit") {
    const rest =
      first === "Committed"
        ? "The first order used the others."
        : first === "Reserved"
          ? "The others are set aside for the first order."
          : "The others are held until somebody finds out what became of the first order.";
    return { kind: "bad", word: "Refused", code: error, text: `A second order needs 6 moves and only ${now.free} are left. ${rest}` };
  }
  if (error === "Duplicate") return { kind: "bad", word: "Refused", code: error, text: "It has been ordered again already." };
  if (error) {
    const why: Partial<Record<Move, string>> = {
      send: first === "Aborted" ? "This order is closed, and your yes with it." : "It has been sent once, and a yes works once.",
      cancel: first === "Aborted" ? "There is nothing left to call off." : "It has already been sent. Nobody can call back an arm that has moved.",
      lose: first === "Unknown" ? "The camera is dark already." : "There is no move to watch.",
      yes: "The books aren’t waiting for an answer about it.",
      no: "The books aren’t waiting for an answer about it.",
    };
    return { kind: "bad", word: "Refused", code: error, text: why[move] ?? "The books don’t accept that now." };
  }
  switch (move) {
    case "send":
      return { kind: "ok", word: "Sent", code: first, text: "The order is on its way. Its 6 moves are held until somebody has seen what came of it." };
    case "lose":
      return { kind: "unknown", word: "Unknown", code: first, text: "Maybe the arm moved and maybe it didn’t. The 6 moves stay held, as if it had." };
    case "again":
      return { kind: "ok", word: "Set aside", code: now.states["2"], text: "The first order used nothing, so there is room for another." };
    case "cancel":
      return { kind: "ok", word: "Called off", code: first, text: "It had not been sent, so its 6 moves are free again." };
    case "rewind":
      return first === "Unknown" || first === "Dispatched"
        ? { kind: "unknown", word: "Rewound", code: first, text: "The AI has forgotten the order. The books haven’t: 6 moves are still held, and the incident count went up." }
        : { kind: "ok", word: "Rewound", code: first, text: `Whatever had not been sent is called off. The incident count is now ${now.incidents}.` };
    case "yes":
      return { kind: "ok", word: "Settled", code: first, text: "The arm did move, so its 6 moves are used." };
    case "no":
      return { kind: "ok", word: "Settled", code: first, text: "The arm never moved, so its 6 moves are free again." };
  }
}

export default async function aftermath(root: HTMLElement) {
  const trail = $(root, "[data-trail]");
  const budget = $(root, "[data-budget]");
  const file = $(root, "[data-file]");
  const every = $<HTMLButtonElement>(root, "[data-every]");
  const mend = $<HTMLButtonElement>(root, "[data-mend]");
  const cut = $<HTMLButtonElement>(root, "[data-cut]");
  /** Every move so far, and those of them the books accepted, which are the ones the record keeps. */
  let moves: Move[] = [];
  let kept: Move[] = [];
  /** The bits that somebody flipped, and whether the last record was cut off. */
  let flipped: number[] = [];
  let short = false;
  let sizes: number[] = [];
  /** Goes up with every question about the record. */
  let turn = 0;

  const replay = latest((damage: Parameters<typeof journal>[1]) => rules<Journal>(journal(kept, damage)), drawn);
  /** Asks for the file with the damage done to it so far. */
  function lay() {
    turn++;
    return replay({ flip: flipped, ...(short ? { cut: sizes.at(-2) } : {}) });
  }
  /** The file as it lies on the disk, a square for each byte, with the records told apart. */
  function drawn(now: Journal) {
    sizes = now.ends;
    const bytes = now.bytes.match(/../g)!;
    const bad = new Set(flipped.map((b) => Math.floor(b / 8)));
    let from = 0;
    file.innerHTML = now.ends
      .map((end, r) => {
        const cells = bytes.slice(from, end);
        const html = `<span class="rec r${r % 4}" title="${r ? `Entry ${r}: ${r === 1 ? "set aside 6" : NAMES[kept[r - 2]!]}` : "Header"}">${cells.map((b, i) => `<i data-at="${from + i}"${bad.has(from + i) ? ' class="bad"' : ""}>${b}</i>`).join("")}</span>`;
        from = end;
        return cells.length ? html : "";
      })
      .join("");
    const { error } = now.replay;
    const verdict = $(root, "[data-replay]");
    verdict.dataset.kind = error ? "bad" : "ok";
    verdict.innerHTML = error
      ? `<b>Refused</b><code>${esc(error)}</code><span>${error === "BehindAnchor" ? "It ends before the last entry that was confirmed." : error === "Binding" ? "It is not the record of this night." : "It isn’t replayed from here on, and nothing is guessed."}</span>`
      : `<b>Replays</b><code>${now.replay.sequence} entries</code><span>${now.replay.available} moves left, as in the books above.</span>`;
    $(root, '[data-n="size"]').textContent = count(bytes.length);
    mend.disabled = !flipped.length && !short;
    cut.disabled = short;
  }
  const books = latest((asked: Move[]) => rules<Rights>(ledger(asked)), settled);
  function settled({ steps }: Rights, asked: Move[]) {
    const now = steps.at(-1)!;
    kept = asked.filter((_, i) => !steps[i + 1]!.error);
    for (const part of ["free", "held", "spent"] as const) {
      $(root, `[data-n="${part}"]`).textContent = String(now[part]);
      $(root, `[data-part="${part}"]`).style.flexGrow = String(now[part]);
    }
    budget.setAttribute("aria-label", `${now.spent} moves used, ${now.held} in doubt, ${now.free} left`);
    trail.innerHTML = steps
      .map((s, i) => {
        const move = asked[i - 1];
        const word = s.error ?? (move === "again" ? s.states["2"]! : s.states["1"]!);
        const tone = s.error ? "bad" : word === "Unknown" ? "open" : "";
        return `<li><span>${esc(move ? NAMES[move] : "set aside 6 for the order")}</span><code class="${tone}">${esc(word)}</code></li>`;
      })
      .slice(-7)
      .join("");
    const last = asked.at(-1);
    tell(root, last ? describe(last, now) : { kind: "held", word: "Ready", code: "Reserved", text: "The order is approved, and 6 of the 10 moves are set aside for it." });
    flipped = [];
    short = false;
    return lay();
  }

  for (const b of $$(root, "[data-move]"))
    b.addEventListener("click", () => {
      moves = [...moves, b.dataset.move as Move];
      void books(moves);
    });
  $(root, "[data-restart]").addEventListener("click", () => {
    moves = [];
    void books(moves);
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
    const mine = turn;
    const { every: all } = await rules<Journal>(journal(kept, { every: true }));
    if (!reduced) {
      file.classList.add("sweep");
      await new Promise((done) => setTimeout(done, 900));
      file.classList.remove("sweep");
    }
    every.disabled = false;
    // Something else has been done to the record in the meantime, and what came of that stands there now.
    if (mine !== turn) return;
    const verdict = $(root, "[data-replay]");
    verdict.dataset.kind = all!.tried === all!.refused ? "ok" : "bad";
    verdict.innerHTML = `<b>${all!.tried === all!.refused ? "All refused" : `${count(all!.tried - all!.refused)} got through`}</b><code>${count(all!.refused)} / ${count(all!.tried)}</code><span>Every bit of the record was flipped once, and each damaged copy was replayed.</span>`;
  });
  moves = [...START];
  await books(moves);
}
