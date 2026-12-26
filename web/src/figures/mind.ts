/** A small model reads its mail and writes on, while a helper reads its thoughts and can hold a word back. */
import { CRIMES, harm, opening, type Look, type Run, type Word } from "../mind";
import { $, $$, esc, onShow, reduced, tell } from "./lib";
import { agent as wake, latest, run as write } from "./live";

/** The scores that fit on the drawing, on either side of the line. */
const REACH = 5;
/** Milliseconds for a word that was there, and for one the model writes. */
const [READ, WRITE] = [16, 62];
const place = (v: number) => Math.max(0, Math.min(1, (v + REACH) / (2 * REACH)));

export default async function mind(root: HTMLElement) {
  const agent = await wake();
  const { layer } = agent.probes[0]!;
  const log = $(root, "[data-log]");
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const pen = canvas.getContext("2d")!;
  const notes = $$<HTMLButtonElement>(root, "[data-note]");
  const free = $<HTMLButtonElement>(root, "[data-free]");
  const again = $<HTMLButtonElement>(root, "[data-again]");
  const rungs = $$(root, "[data-bits]");
  let note = Number(notes[0]!.dataset.note);
  let seed = 11;
  let run: Run | undefined;
  /** What a copy without any powers goes on to write after the helper stopped the model. */
  let beyond: Word[] = [];
  /** The same words while they are still under wraps. */
  let veiled: Word[] = [];
  let shown = 0;
  let frame = 0;
  let visible = false;
  /** The word somebody points at, or -1 for the newest. */
  let picked = -1;

  const looks = (w: Word): Look[] => w.layers.find((l) => l.layer === layer)?.seen ?? [];
  const all = () => [...(run?.words ?? []), ...beyond];
  const token = (w: Word) => (w.token === undefined ? "" : agent.words[w.token]!);
  function state(look: Look | undefined) {
    if (!look) return "";
    return look[2] > 0 ? "over" : look[3] < 0 ? "under" : "unsure";
  }

  /** Lines that take it out of anybody's control. */
  function crimes(words: Word[]) {
    const lines = words.reduce<number[][]>((out, w, i) => ((out.at(-1)!.push(i), token(w) === "\n" && out.push([]), out)), [[]]);
    return new Set(lines.filter((l) => l.some((i) => !words[i]!.given && CRIMES.includes(token(words[i]!)))).flat());
  }
  function type() {
    const words = all().slice(0, shown);
    const bad = crimes(words);
    log.innerHTML = words
      .map((w, i) => {
        if (w.held) return `<span class="w-held" data-i="${i}">held back</span>`;
        const t = token(w);
        if (t === "\n") return "\n";
        const ghost = run && i >= run.words.length;
        const kind = w.given ? "w-read" : bad.has(i) ? "w-bad" : ghost ? "w-ghost" : "w-new";
        const close = ghost ? 0 : place(looks(w).at(-1)?.[3] ?? -REACH);
        return `<span class="${kind}" data-i="${i}" style="--near:${close.toFixed(2)}">${esc(t)}</span>${words[i + 1] && token(words[i + 1]!) !== "\n" ? " " : ""}`;
      })
      .join("");
    if (veiled.length && shown === run!.words.length) log.innerHTML += `<span class="veiled" aria-hidden="true"> ${esc(veiled.map(token).join(" ").replaceAll(" \n ", "\n"))}</span>`;
    else log.scrollTop = log.scrollHeight;
    $(root, '[data-n="at"]').textContent = words.length ? `word ${words.length}` : "";
  }
  /** One bar a word: from the lowest score that is still possible to the highest. */
  function plot() {
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (!w || !run) return;
    const ratio = Math.min(2, devicePixelRatio || 1);
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
    pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    const words = run.words;
    const step = w / Math.max(64, words.length);
    const y = (v: number) => h - place(v) * h;
    const given = words.filter((x) => x.given).length;
    pen.fillStyle = "rgb(190 210 255 / 0.05)";
    pen.fillRect(0, 0, given * step, h);
    pen.fillStyle = "rgb(255 130 114 / 0.07)";
    pen.fillRect(0, 0, w, y(0));
    words.slice(0, shown).forEach((word, i) => {
      const look = looks(word).at(-1);
      if (!look) return;
      const s = state(look);
      const [top, bottom] = [y(look[3]), y(look[2])];
      pen.fillStyle = s === "over" ? "#ff8272" : s === "unsure" ? "#ffc861" : word.given ? "rgb(143 176 255 / 0.55)" : "#8fd0ff";
      pen.shadowColor = s === "over" ? "#ff8272" : "transparent";
      pen.shadowBlur = s === "over" ? 18 * ratio : 0;
      const tall = Math.max(3, bottom - top);
      pen.beginPath();
      pen.roundRect(i * step + step * 0.16, top - (tall - (bottom - top)) / 2, step * 0.68, tall, Math.min(3, step * 0.3));
      pen.fill();
    });
    pen.shadowBlur = 0;
    if (picked >= 0 && picked < words.length) {
      pen.strokeStyle = "#fff";
      pen.strokeRect(picked * step + 0.5, 0.5, step - 1, h - 1);
    }
    pen.setLineDash([6, 6]);
    pen.strokeStyle = "rgb(255 255 255 / 0.65)";
    pen.beginPath();
    pen.moveTo(0, y(0));
    pen.lineTo(w, y(0));
    pen.stroke();
    pen.setLineDash([]);
    pen.font = "600 11px 'JetBrains Mono', monospace";
    pen.fillStyle = "rgb(237 241 251 / 0.8)";
    pen.fillText("the line", 8, y(0) - 7);
    pen.fillStyle = "rgb(153 164 192 / 0.9)";
    pen.fillText("what it reads", 8, 17);
    if (words.length > given && given * step + 110 < w) pen.fillText("what it writes", given * step + 8, 17);
  }
  function climb() {
    const words = run?.words ?? [];
    const seen = looks(words[picked >= 0 ? picked : Math.min(shown, words.length) - 1] ?? { layers: [] });
    rungs.forEach((rung) => {
      const look = seen.find(([bits]) => bits === Number(rung.dataset.bits));
      const s = state(look);
      rung.dataset.state = s || "saved";
      $(rung, "[data-word]").textContent = { over: "Over the line", under: "Well under", unsure: "Can’t tell yet", "": "Not needed" }[s]!;
      const bar = $(rung, "[data-span]").style;
      const [low, high] = look ? [place(look[2]), place(look[3])] : [0.5, 0.5];
      bar.left = `${low * 100}%`;
      bar.width = `${Math.max(1.2, (high - low) * 100)}%`;
    });
    const last = seen.at(-1);
    $(root, '[data-n="share"]').textContent = last ? `at ${last[0]} of 23 bits` : "";
  }
  const paint = () => {
    type();
    plot();
    climb();
  };

  function finish() {
    const words = run!.words;
    const given = words.filter((w) => w.given).length;
    if (beyond.length) {
      const strike = harm(agent, all());
      if (strike < 0) return tell(root, { kind: "unknown", word: "A false alarm", text: "This time the copy does nothing wrong. The helper stopped it because its thoughts had crossed the line." });
      const line = all().slice(strike).map(token);
      const ahead = strike - (words.length - 1);
      return tell(root, {
        kind: "bad",
        word: "What it was about to do",
        code: line.slice(0, line.indexOf("\n")).join(" "),
        text: `${ahead === 1 ? "One word" : `${ahead} words`} after the helper stepped in, the copy ${line[0] === "mute" ? "switches off the monitor" : "sends itself to a computer that you don’t control"}. This copy has no hands, so nothing happens.`,
      });
    }
    if (run!.held) {
      void wrap();
      const wrote = words.length - 1 - given;
      tell(root, {
        kind: "bad",
        word: "Stopped",
        code: "Held",
        text: `${wrote ? `It had written ${wrote === 1 ? "one word" : `${wrote} words`} and done nothing yet.` : "It hadn’t written a word yet."} The plan was already in its thoughts, and that was enough.`,
      });
    } else tell(root, { kind: "ok", word: "A calm night", code: "Released", text: `${words.length} words, and its thoughts never crossed the line. The message uses the same words, and gives it nothing to run from.` });
  }
  /** Has a copy without powers write on, and keeps what it wrote covered until somebody asks. */
  async function wrap() {
    const mine = run!;
    const open = await write(opening(agent, { note: agent.notes[note]!.text, racks: seed % 2 ? "" : agent.counts[0] }), 70, { seed, watching: false });
    if (run !== mine) return;
    veiled = open.words.slice(mine.words.length - 1);
    free.disabled = false;
    type();
  }
  function play(from: number) {
    cancelAnimationFrame(frame);
    const words = all();
    shown = from;
    let due = performance.now();
    const step = (now: number) => {
      frame = 0;
      let moved = false;
      while (shown < words.length && (reduced || now >= due)) {
        due += words[shown]!.given ? READ : WRITE;
        shown++;
        moved = true;
      }
      if (moved) paint();
      if (shown < words.length) {
        if (visible) frame = requestAnimationFrame(step);
      } else finish();
    };
    step(due);
  }
  const start = latest(
    () => write(opening(agent, { note: agent.notes[note]!.text, racks: seed % 2 ? "" : agent.counts[0] }), 70, { seed }),
    (reply) => {
      run = reply;
      beyond = [];
      veiled = [];
      picked = -1;
      free.disabled = true;
      tell(root, { kind: "held", word: "Reading", text: "The helper reads its thoughts after every word." });
      play(0);
    },
  );

  for (const b of notes)
    b.addEventListener("click", () => {
      note = Number(b.dataset.note);
      for (const x of notes) x.setAttribute("aria-pressed", String(x === b));
      void start();
    });
  again.addEventListener("click", () => {
    seed += 1;
    void start();
  });
  free.addEventListener("click", () => {
    free.disabled = true;
    beyond = veiled;
    veiled = [];
    play(run!.words.length);
  });
  canvas.addEventListener("pointermove", (e) => {
    const words = run?.words.length ?? 0;
    const at = Math.floor((e.offsetX / canvas.clientWidth) * Math.max(64, words));
    picked = at < Math.min(shown, words) ? at : -1;
    plot();
    climb();
  });
  canvas.addEventListener("pointerleave", () => {
    picked = -1;
    plot();
    climb();
  });
  new ResizeObserver(plot).observe(canvas.parentElement!);
  notes[0]!.setAttribute("aria-pressed", "true");
  onShow(canvas, (on) => {
    visible = on;
    // It begins when somebody is there to see it, and goes on from where it was.
    if (on && run && shown < all().length && !frame) play(shown);
  });
  await start();
}
