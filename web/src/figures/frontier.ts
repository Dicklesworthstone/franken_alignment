/** Sixteen readings from one run, of which one may have gone missing. */
import answers from "../recorded/frontier.json";
import { $$, tell } from "./lib";

const covers = answers as boolean[];

export default function frontier(root: HTMLElement) {
  const readings = $$(root, "[data-reading]");
  let lost = 0;
  function show() {
    readings.forEach((r, i) => {
      r.setAttribute("aria-pressed", String(i + 1 === lost));
      r.setAttribute("aria-label", `Reading ${i + 1}${i + 1 === lost ? ", lost" : ""}`);
      // Everything after a gap was read, and still can't be relied on.
      r.classList.toggle("after", lost > 0 && i + 1 > lost);
    });
    if (covers[lost]) tell(root, { kind: "ok", word: "Clean", text: `All ${readings.length} readings are there, and every one was checked.` });
    else tell(root, { kind: "held", word: "Not clean", code: "covers_closed_scope: false", text: `The other ${readings.length - 1} look fine, but reading ${lost} never arrived, and the run can’t be called clean without it.` });
  }
  readings.forEach((r, i) =>
    r.addEventListener("click", () => {
      lost = lost === i + 1 ? 0 : i + 1;
      show();
    }),
  );
  show();
}
