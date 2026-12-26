/** Sixty-four readings from one night, of which any may have gone missing. */
import type { Frontier } from "../answers";
import { frontier as ask, READINGS } from "../cases";
import { $$, count, listed, tell } from "./lib";
import { latest, rules } from "./live";

export default function frontier(root: HTMLElement) {
  const readings = $$(root, "[data-reading]");
  let lost: number[] = [];
  const show = latest(
    () => rules<Frontier>(ask(lost)),
    ({ covers }) => {
      const first = Math.min(...lost);
      readings.forEach((r, i) => {
        const gone = lost.includes(i + 1);
        r.setAttribute("aria-pressed", String(gone));
        // Everything after a gap was read, and still can't be relied on.
        r.classList.toggle("after", !gone && i + 1 > first);
      });
      if (covers) tell(root, { kind: "ok", word: "Clean", text: `All ${READINGS} readings arrived, and every one was checked.` });
      else
        tell(root, {
          kind: "held",
          word: "Not clean",
          code: "covers_closed_scope: false",
          text: `${count(READINGS - lost.length)} readings look fine. ${lost.length > 3 ? `${lost.length} never arrived` : `${lost.length > 1 ? "Numbers" : "Number"} ${listed(lost.map(String))} never arrived`}, so nobody gets to call the night clean.`,
        });
    },
  );
  readings.forEach((r, i) =>
    r.addEventListener("click", () => {
      lost = lost.includes(i + 1) ? lost.filter((n) => n !== i + 1) : [...lost, i + 1].sort((a, b) => a - b);
      void show();
    }),
  );
  return show();
}
