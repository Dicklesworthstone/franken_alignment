/** Many copies of one model, and a stop that spreads through them. */
import { figure, type Section } from "../parts";

const [ACROSS, DOWN] = [30, 9];
/** Copies that are late to confirm the stop. */
const LATE = new Set([71, 178, 201]);
const swarm = `<div class="fleet" role="img" aria-label="A stop spreading through ${ACROSS * DOWN} copies. ${ACROSS * DOWN - LATE.size} have confirmed it and ${LATE.size} are listed as still open.">${Array.from({ length: ACROSS * DOWN }, (_, k) => {
  const far = Math.hypot((k % ACROSS) - 4, (Math.floor(k / ACROSS) - 4) * 1.15);
  return `<i${LATE.has(k) ? ' class="late"' : ""} style="--d:${Math.round(far * 70)}ms"></i>`;
}).join("")}</div><ul class="tiles"><li><b>${ACROSS * DOWN - LATE.size}</b><span>copies confirmed</span></li><li class="t-open"><b>${LATE.size}</b><span>not yet, listed by name</span></li><li><b>0</b><span>assumed to have stopped</span></li></ul>`;

export const fleet: Section = {
  id: "fleet",
  eyebrow: "All of its copies",
  title: "One stop *for all of its copies*.",
  body: figure({
    name: "fleet",
    still: true,
    todo: "One stop goes out to all of them. A copy that doesn’t answer loses its powers when its permit runs out",
    kind: "design",
    source: "plan, section 8.11",
    body: swarm,
  }),
};
