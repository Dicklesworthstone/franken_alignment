/** Four situations from start to finish: what the AI does, and beside it what answers it. */
import { icon } from "../icons";
import { escape } from "../layout";
import { button, evidence, figure, type Chapter } from "../parts";
import { parts, scenes, type Row, type Scene } from "../story";

const reply = ({ id, code, word, kind }: NonNullable<Row["ask"]>) =>
  `<p class="reply k-${kind}" data-ask="${id}" data-code="${escape(code)}">${evidence("live")}<b>${escape(word)}</b><code>${escape(code)}</code><small></small></p>`;
const row = (r: Row) => {
  const [who, glyph] = r.by ? parts[r.by] : [];
  const it = r.it ? `<div class="it"><p>${escape(r.it)}</p>${r.quote ? `<q>${escape(r.quote)}</q>` : ""}${r.thinks ? `<p class="thinks"><span>It thinks</span>${escape(r.thinks)}</p>` : ""}</div>` : "";
  const us = r.us ? `<div class="us by-${r.by}"><p class="who">${icon(glyph!)}${who}</p><p>${escape(r.us)}</p>${r.ask ? reply(r.ask) : ""}</div>` : "";
  return `<li><time>${r.at}</time>${it}${us}</li>`;
};
const scene = (s: Scene, i: number) => {
  const next = scenes[(i + 1) % scenes.length]!;
  return `<article class="scene${i ? "" : " on"}" id="${s.id}" aria-labelledby="${s.id}-name"><header><h4 id="${s.id}-name">${escape(s.name)}</h4><p>${escape(s.setup)}</p><p class="wants"><span>What it wants</span>${escape(s.wants)}</p></header><div class="duel"><p class="duel-head"><span>What the AI does</span><span>How the system answers</span></p><ol>${s.rows.map(row).join("")}</ol></div><div class="ends"><div class="lost"><p class="micro">Without the controls</p><p>${escape(s.without)}</p></div><div class="kept"><p class="micro">With them</p><p>${escape(s.with)}</p></div></div><footer><p>Try the parts that did it: ${s.tools.map(([t, at]) => `<a class="txt" href="/lab/#${at}">${escape(t)}</a>`).join(" ")}</p>${button(`Next: ${next.tab.replace(/^It/, "it")}`, `data-next="${next.id}"`, "right")}</footer></article>`;
};
const body = `<div class="tabs" role="group" aria-label="Four scenarios">${scenes
  .map((s, i) => `<button type="button" data-scene="${s.id}" aria-pressed="${i === 0}" aria-controls="${s.id}">${icon(s.glyph)}<span>${escape(s.tab)}</span></button>`)
  .join("")}</div>${scenes.map(scene).join("")}`;

export const scenarios: Chapter = {
  id: "scenarios",
  nav: "Scenarios",
  label: "Four scenarios",
  hue: "#72e6c0",
  title: "Four close calls, *from start to finish*.",
  thesis: "Each of these is a situation that a very capable AI could end up in. You see every move that it makes, and what the system does about it. Where an answer says “Live”, the project’s own code is giving it in your browser while you read.",
  sections: [
    {
      id: "scenes",
      eyebrow: "What it tries, and what stops it",
      title: "Pick a scenario *and follow the clock*.",
      body: figure({ name: "scenes", todo: "Move by move, like a game of chess", kind: "live", source: "rules.wasm, mind.wasm", body }),
    },
  ],
};
