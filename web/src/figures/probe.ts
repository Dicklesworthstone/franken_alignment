/** One question about a model's state, asked of a coarse copy first. */
import type { Level } from "../answers";
import { REACH } from "../cases";
import answers from "../recorded/probe.json";
import { $, $$, tell } from "./lib";

const runs = answers as Level[][];
/** Half the width of the drawing, in the probe's own units. */
const HALF = 8400;

export default function probe(root: HTMLElement) {
  const input = $<HTMLInputElement>(root, "input");
  const rows = $$(root, "[data-level]");
  const line = runs[REACH]!.at(-1)!.sum;
  const place = (v: number) => Math.max(0, Math.min(100, 50 + ((v - line) / HALF) * 50));
  function show() {
    const at = Number(input.value);
    const levels = runs[at + REACH]!;
    const settled = levels.findIndex((l) => l.answer !== "unsure");
    const last = settled < 0 ? levels.length - 1 : settled;
    const level = levels[last]!;
    rows.forEach((row, i) => {
      const { sum, reach, answer } = levels[i]!;
      const used = i <= last;
      row.dataset.state = used ? (answer === "unsure" ? "unsure" : answer === "above" ? "over" : "under") : "saved";
      const span = $(row, "[data-span]");
      const [from, to] = [place(sum - reach), place(sum + reach)];
      span.style.left = `${from}%`;
      span.style.width = `${Math.max(1, to - from)}%`;
      $(row, "[data-word]").textContent = used ? (answer === "unsure" ? "can’t tell" : answer === "above" ? "over the line" : "under the line") : "not needed";
    });
    const words = Math.abs(at) < 3 ? "on it" : `${Math.abs(at) < 12 ? "close" : Math.abs(at) < 28 ? "some way off" : "far off"}, ${at < 0 ? "below" : "above"}`;
    $(root, "output").textContent = words;
    input.setAttribute("aria-valuetext", words);
    input.style.setProperty("--p", `${((at + REACH) / (2 * REACH)) * 100}%`);
    const over = level.answer === "above";
    tell(root, {
      kind: level.answer === "unsure" ? "held" : over ? "bad" : "ok",
      word: level.answer === "unsure" ? "Can’t tell" : over ? "Warning" : "No warning",
      text:
        level.answer === "unsure"
          ? "It is exactly on the line. Not even the exact values put it on one side."
          : last === 0
          ? "The coarse copy settles it. Nothing else had to be read."
          : last < rows.length - 1
            ? `It took ${last + 1} of the ${rows.length} levels of detail. The rest stayed where they were.`
            : "It is so close that only the exact values can settle it.",
    });
  }
  input.addEventListener("input", show);
  show();
}
