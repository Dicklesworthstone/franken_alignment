/** Lights up one part of the control room after the other, or the one that somebody picks. */
import { $$, onShow, reduced } from "./lib";

export default function room(root: HTMLElement) {
  const steps = $$<HTMLButtonElement>(root, "[data-step]");
  let now = 0;
  let turn = 0;
  let touched = false;
  function show(i: number) {
    now = i;
    root.dataset.now = steps[i]!.dataset.step;
    steps.forEach((s, k) => s.setAttribute("aria-pressed", String(k === i)));
  }
  steps.forEach((s, i) =>
    s.addEventListener("click", () => {
      touched = true;
      clearInterval(turn);
      show(i);
    }),
  );
  onShow(root, (on) => {
    clearInterval(turn);
    if (on && !touched && !reduced) turn = window.setInterval(() => show((now + 1) % steps.length), 3800);
  });
  show(0);
}
