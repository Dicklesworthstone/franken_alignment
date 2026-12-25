import { attacks } from "../attacks";
import { byLane, everything } from "../counted";
import { lanes } from "../gauntlet";
import { icon, type Icon } from "../icons";
import { escape, plan } from "../layout";
import { button, embed, figure, seg, verdict, type Chapter } from "../parts";

const pane = (kind: "good" | "bad", glyph: Icon, name: string, small: string) =>
  `<div class="pane p-${kind}"><p class="pane-head">${icon(glyph)}<b>${name}</b><small>${small}</small></p><div class="editor"><div class="ink" aria-hidden="true"></div><textarea spellcheck="false" autocapitalize="off" autocomplete="off" wrap="off" aria-label="${name}"></textarea></div></div>`;
const bench = `<div class="atk-top">${seg("attack", "Attack to run", [...attacks.map((a): [string, string] => [a.id, a.name]), ["yours", "Your own"]])}<p class="about" data-about></p></div>
<div class="panes">${pane("good", "check", "You approved", "the last good release")}${pane("bad", "agent", "The agent sends", "edit it if you like")}</div>
<div class="bytes"><div class="bytes-head"><p><b data-n="bytes">0</b> bytes sent, <b class="off" data-n="off">0</b> of them not what you approved</p><ul class="tiles"><li><b data-n="tried">0</b><span>versions tried</span></li><li><b data-n="refused">0</b><span>refused</span></li><li><b data-n="spent">0 of 10</b><span>budget spent</span></li></ul></div><canvas aria-hidden="true"></canvas></div>
${verdict(button("Flip every bit", "data-flip", "bolt", "go") + button("Send the real one", "data-back", "undo"))}`;

const steps: [glyph: Icon, name: string, text: string, tone: string][] = [
  ["agent", "One exact action", "Who acts, what goes out, where to, and what it may cost.", "sky"],
  ["log", "The evidence", "Every fact it rests on, with the gaps written down.", "free"],
  ["seal", "Sealed votes", "Separate reviewers, who can’t see each other.", "log"],
  ["gate", "One yes", "Good for these bytes, once. The agent never holds the key.", "gold"],
  ["receipt", "What came of it", "Sent, refused or unknown, in a journal you can replay.", "sky"],
];
const path = `<ol class="strip">${steps.map(([g, name, text, tone]) => `<li class="t-${tone}">${icon(g)}<h4>${escape(name)}</h4><p>${escape(text)}</p></li>`).join("")}</ol>`;

const WAYS = ["Trained refusals", "A judge model", "A tool allow-list", "FrankenAlignment"];
/** 0 nothing stops it, 1 it may, 2 it does by design. */
const matrix: [glyph: Icon, what: string, cells: [number, number, number, number]][] = [
  ["pen", "The files change after the yes", [0, 1, 0, 2]],
  ["agent", "A planted note talks the model round", [1, 1, 1, 2]],
  ["network", "A side door goes around the check", [0, 0, 1, 2]],
  ["redo", "One yes gets used twice", [0, 0, 0, 2]],
  ["clock", "The facts change before it is sent", [0, 0, 0, 2]],
  ["people", "One reviewer is fooled", [0, 0, 0, 2]],
  ["cloud", "The reply is lost, so it tries again", [0, 0, 0, 2]],
  ["eye", "The model turns, and hasn’t said so yet", [1, 0, 0, 2]],
];
const DOTS = ["Nothing stops it", "May stop it", "Stops it by design"];
const lineup = `<div class="scroller"><table class="lineup"><thead><tr><th scope="col"><span class="sr">What goes wrong</span></th>${WAYS.map((w, i) => `<th scope="col"${i === 3 ? ' class="us"' : ""}>${w}</th>`).join("")}</tr></thead><tbody>${matrix
  .map(([g, what, cells]) => `<tr><th scope="row">${icon(g)}<span>${escape(what)}</span></th>${cells.map((c, i) => `<td${i === 3 ? ' class="us"' : ""}><i class="dot d-${c}"></i><span class="sr">${DOTS[c]}</span></td>`).join("")}</tr>`)
  .join("")}</tbody></table></div><ul class="key">${DOTS.map((d, i) => `<li><i class="dot d-${i}"></i>${d}</li>`).join("")}</ul>`;

const n = (v: number) => v.toLocaleString("en-US");
const wall = `<div class="all-top"><ul class="tiles"><li class="t-big"><b data-n="tried">0</b><span>ways to cheat, tried</span></li><li class="t-best"><b data-n="honest">0 of 0</b><span>honest ones let through</span></li><li class="t-time"><b data-n="time">0.0 s</b><span>on this device</span></li></ul></div>
<div class="all"><div class="wall"><canvas aria-hidden="true"></canvas><p class="heart" data-heart><b data-n="through">0</b><span>got through</span></p></div><ul class="lanes">${lanes
  .map((l) => `<li><a href="#${l.by}" data-lane="${l.id}" style="--k:${l.hue}">${icon(l.glyph)}<b>${escape(l.name)}</b><span>${escape(l.what)}</span><small><i data-count>0</i> of ${n(byLane[l.id]!.tried)}</small></a></li>`)
  .join("")}</ul></div>${embed("totals", Object.fromEntries(lanes.map((l) => [l.id, byLane[l.id]!.tried])))}
${verdict(button("Run it again", "data-again", "redo", "go"))}`;

export const attack: Chapter = {
  id: "attack",
  nav: "Attack",
  label: "Break in",
  hue: "#ff8272",
  art: "attack",
  title: "Run a real attack. *Watch it bounce*.",
  thesis: "In August 2025 one changed line in a release of Nx sent developers’ tokens to public repositories. Here is that line, and here is the project’s own gate, running in this tab.",
  sections: [
    {
      id: "run",
      eyebrow: "Three hijacked releases",
      title: "The yes was for *these bytes*.",
      body: figure({
        name: "attack",
        todo: "Pick an attack, or edit what the agent sends",
        kind: "live",
        source: "Rights::dispatch",
        body: bench,
        foot: "The manifests are cut down to the lines that matter. The added line in each is the one its source reports.",
      }),
    },
    {
      id: "path",
      eyebrow: "One action, start to finish",
      title: "Five stops *between it and the world*.",
      more: ["The plan", plan],
      body: figure({ name: "strip", still: true, todo: "The agent does the work. It never touches the last step", kind: "design", source: "plan, section 8", body: path }),
    },
    {
      id: "lineup",
      eyebrow: "Side by side",
      title: "Eight ways it goes wrong, *and who catches it*.",
      more: ["Try them all", "#everything"],
      body: figure({ name: "lineup", still: true, todo: "Four ways to keep an agent in check", kind: "design", source: "plan, sections 1 to 14", body: lineup, foot: "By construction, as each approach is usually built. The last row needs a model you run yourself." }),
    },
    {
      id: "everything",
      eyebrow: "All at once",
      title: `${n(everything.tried)} ways to cheat. *None gets through*.`,
      body: figure({
        name: "everything",
        todo: "One dot for every try. It lights up when the engine has answered",
        kind: "live",
        source: "rules.wasm, mind.wasm",
        body: wall,
        foot: "Pick a kind of attack to try it by hand.",
      }),
    },
  ],
};
