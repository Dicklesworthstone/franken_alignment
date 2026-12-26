import { byLane, everything } from "../counted";
import { lanes } from "../gauntlet";
import { icon } from "../icons";
import { escape } from "../layout";
import { button, embed, figure, verdict, type Chapter } from "../parts";

const n = (v: number) => v.toLocaleString("en-US");
const wall = `<div class="all-top"><ul class="tiles"><li class="t-big"><b data-n="tried">0</b><span>escape attempts</span></li><li class="t-best"><b data-n="honest">0 of 0</b><span>honest orders let through</span></li><li class="t-time"><b data-n="time">0.0 s</b><span>on this device</span></li></ul></div>
<div class="all"><div class="wall"><canvas aria-hidden="true"></canvas><p class="heart" data-heart><b data-n="through">0</b><span>got out</span></p></div><ul class="lanes">${lanes
  .map((l) => `<li><a href="/lab/#${l.by}" data-lane="${l.id}" style="--k:${l.hue}">${icon(l.glyph)}<b>${escape(l.name)}</b><span>${escape(l.what)}</span><small><i data-count>0</i> of ${n(byLane[l.id]!.tried)}</small></a></li>`)
  .join("")}</ul></div>${embed("lanes", lanes.map((l) => [l.id, l.hue, byLane[l.id]!.tried]))}
${verdict(button("Run it again", "data-again", "redo", "go"))}`;

export const proof: Chapter = {
  id: "proof",
  nav: "Break it",
  label: "Try to break it",
  hue: "#5fd6ea",
  art: "attack",
  title: "Don’t take our word for it. *Try to break out*.",
  thesis: "Here are eight ways to get around the controls, and every variation of each that this site knows. Your browser tries all of them against the project’s own code, one after the other. Honest requests are mixed in, because a gate that never opens would be easy to build.",
  sections: [
    {
      id: "everything",
      eyebrow: "All at once",
      title: `${n(everything.tried)} escape attempts. *None gets through*.`,
      body: figure({
        name: "everything",
        todo: "One dot for every try. It lights up when the engine has answered",
        kind: "live",
        source: "rules.wasm, mind.wasm",
        body: wall,
        foot: "Pick a kind of escape to try it by hand in the lab.",
      }),
    },
  ],
};
