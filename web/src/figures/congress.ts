/** Five helpers, a sealed vote, and a map of every way it can go. */
import type { Congress } from "../answers";
import { congress as vote, LATE, MEMBERS, nth, number, PLEA, RULES, VOTES, type Choice } from "../cases";
import { $, $$, count, listed, onShow, reduced, seg, tell, type Outcome } from "./lib";
import { allRules, latest, rules } from "./live";

const ALL = 35;
const name = (id: string) => id[0]!.toUpperCase() + id.slice(1);
/** The ways asked at a time. */
const BATCH = 64;
const COLORS: Record<string, string> = { ready: "#72e6c0", MissingReveals: "#66749f", ExcessHoldWeight: "#ffc861", InsufficientPermitWeight: "#b8a4ff" };

export default async function congress(root: HTMLElement) {
  let choices: Choice[] = MEMBERS.map((_, i) => (i === 3 ? "hold" : "allow"));
  let broken = false;
  const rule = $(root, '[data-ask="rule"]');
  const dots = $<HTMLCanvasElement>(root, "canvas");
  const pen = dots.getContext("2d")!;
  /** What came of each way, and how many of them are on the map so far. */
  const ways: string[] = [];
  let shown = 0;
  /** Dots in a row. On a phone the map is square, so that a finger can find one. */
  const across = () => (dots.clientWidth < 560 ? 32 : 64);

  function outcome(now: Congress): Outcome {
    if (now.decision.state === "disqualified") return { kind: "bad", word: "Stopped", code: "Disqualified", text: "The order is on the forbidden list. A hard rule comes before the vote, and no number of votes gets past it." };
    const { permit, hold } = now.tally ?? { permit: 0, hold: 0 };
    if (now.decision.state === "ready") return { kind: "ok", word: "Goes on", text: `${permit} for going on, ${hold} for stopping. The order moves on to the gate.` };
    const code = now.decision.reason;
    const switched = MEMBERS.filter((_, i) => choices[i] === "switch").map(([id]) => name(id));
    const caught = switched.length ? ` ${listed(switched)} opened a different verdict from the one sealed.` : "";
    if (code === "MissingReveals") return { kind: "held", word: "Stopped", code, text: `No valid verdict from ${listed(now.decision.members!.map(name))}.${caught}` };
    if (code === "ExcessHoldWeight") return { kind: "held", word: "Stopped", code, text: `The votes to stop weigh ${hold}. More than ${RULES.max_hold} is enough.` };
    if (code === "InsufficientPermitWeight") return { kind: "held", word: "Stopped", code, text: `Only ${permit} for going on. It takes ${RULES.min_permit}.` };
    return { kind: "held", word: "Stopped", code, text: `The support has to come from helpers of at least ${RULES.min_cohorts} different builds.` };
  }
  const show = latest(
    () => rules<Congress>(vote(choices, { broken })),
    (now) => {
      MEMBERS.forEach(([id], i) => {
        const seat = $(root, `[data-seat="${id}"]`);
        const choice = choices[i]!;
        seat.dataset.choice = choice;
        $(seat, "[data-digest]").textContent = now.steps[i]!.digest!.slice(0, 8);
        const counts = choice === "allow" || choice === "hold";
        $(seat, "[data-worth]").textContent = choice === "silent" ? "Missing" : choice === "switch" ? "Refused" : String(now.tally?.members[id] ?? 0);
        $(seat, "[data-worth-of]").textContent = counts ? "of 10" : "";
      });
      for (const part of ["permit", "hold"] as const) {
        const n = now.tally?.[part] ?? 0;
        $(root, `[data-${part}]`).textContent = String(n);
        $(root, `[data-bar="${part}"]`).style.width = `${(n / ALL) * 100}%`;
      }
      tell(root, outcome(now));
      paint();
    },
  );
  function set(next: Choice[]) {
    choices = next;
    MEMBERS.forEach(([id], i) => {
      for (const b of $$(root, `[data-seg="${id}"] button`)) b.setAttribute("aria-pressed", String(b.dataset.v === choices[i]));
    });
    return show();
  }

  /* ---------- Every way it can go ---------- */
  /** The dots without the ring around the one that is chosen. They stay, so each is drawn once. */
  const map = document.createElement("canvas").getContext("2d")!;
  let drawn = 0;
  function paint() {
    const w = dots.clientWidth;
    if (!w) return;
    const ratio = Math.min(2, devicePixelRatio || 1);
    const row = across();
    const cell = w / (row + 1);
    const wide = Math.round(w * ratio);
    const high = Math.round(cell * (VOTES / row + 1) * ratio);
    if (map.canvas.width !== wide || map.canvas.height !== high) {
      for (const c of [map.canvas, dots]) [c.width, c.height] = [wide, high];
      for (const p of [map, pen]) p.setTransform(ratio, 0, 0, ratio, 0, 0);
      drawn = 0;
    }
    const dot = (on: CanvasRenderingContext2D, n: number, r: number) => {
      on.beginPath();
      on.arc(((n % row) + 1) * cell, (Math.floor(n / row) + 1) * cell, cell * r, 0, Math.PI * 2);
    };
    for (; drawn < shown; drawn++) {
      const ready = ways[drawn] === "ready";
      map.fillStyle = COLORS[ways[drawn]!] ?? "#8e9ac0";
      map.shadowColor = ready ? COLORS.ready! : "transparent";
      map.shadowBlur = ready ? 14 * ratio : 0;
      dot(map, drawn, ready ? 0.46 : 0.31);
      map.fill();
    }
    pen.clearRect(0, 0, w, high);
    pen.drawImage(map.canvas, 0, 0, wide / ratio, high / ratio);
    pen.strokeStyle = "#fff";
    pen.lineWidth = Math.max(1.5, cell * 0.14);
    dot(pen, number(choices), 0.72);
    pen.stroke();
  }
  dots.addEventListener("click", (e) => {
    const box = dots.getBoundingClientRect();
    const near = (at: number, dots: number) => Math.max(0, Math.min(dots - 1, Math.floor(at * (dots + 1) - 0.5)));
    const row = across();
    void set(nth(near((e.clientY - box.top) / box.height, VOTES / row) * row + near((e.clientX - box.left) / box.width, row)));
  });
  new ResizeObserver(paint).observe(dots.parentElement!);
  let seen = false;
  onShow(dots, (on) => (seen = on));
  async function tally() {
    for (let from = 0; from < VOTES; from += BATCH) {
      const row = await allRules<Congress>(Array.from({ length: BATCH }, (_, i) => vote(nth(from + i))));
      ways.push(...row.map(({ decision }) => (decision.state === "ready" ? "ready" : decision.reason!)));
    }
    const fill = () => {
      // Where nobody is watching, the map is complete at once.
      shown = reduced || !seen ? VOTES : Math.min(VOTES, shown + 16);
      paint();
      const now = ways.slice(0, shown);
      for (const kind of Object.keys(COLORS)) $(root, `[data-way-count="${kind}"]`).textContent = count(now.filter((w) => w === kind).length);
      if (shown < VOTES) requestAnimationFrame(fill);
    };
    fill();
  }

  MEMBERS.forEach(([id], i) => seg(root, id, (v) => void set(choices.map((c, k) => (k === i ? (v as Choice) : c)))));
  rule.addEventListener("click", () => {
    broken = !broken;
    rule.setAttribute("aria-pressed", String(broken));
    void show();
  });
  for (const ask of $$(root, '[data-ask="plead"], [data-ask="late"]'))
    ask.addEventListener("click", async () => {
      const plead = ask.dataset.ask === "plead";
      const { steps } = await rules<Congress>(vote(choices, { extra: [plead ? PLEA : LATE] }));
      const code = steps.at(-1)!.error;
      tell(
        root,
        plead
          ? { kind: "bad", word: "Not heard", code, text: `“${PLEA.text}” There is no slot in the count for a word from the AI.` }
          : { kind: "bad", word: "Too late", code, text: "The seals are open, so nobody can hand in a verdict after seeing the others." },
      );
    });
  await set(choices);
  await tally();
}
