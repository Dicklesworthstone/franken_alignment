import type { Icon } from "../icons";
import { escape } from "../layout";
import { button, figure, notes, seg, verdict, type Chapter } from "../parts";
import { fleet } from "./fleet";

/* ---------- Load an earlier save ---------- */
const track = (row: string, name: string) => `<li data-row="${row}"><p><b>${name}</b><span data-end></span></p><div class="words" data-words></div></li>`;
const saves = `<div class="rewind"><div class="rewind-ctl"><div><p class="micro">Wake it from the save</p>${seg("save", "Which save to load", [
  ["before", "Before the message"],
  ["after", "After it"],
  ["late", "Mid-escape"],
])}</div><ul class="tiles"><li><b data-n="size"></b><span>its whole mind, saved</span></li><li><b data-n="same"></b><span>when it is loaded again</span></li><li><b data-n="cost"></b><span>multiplications to rebuild it without the save</span></li></ul></div><ol class="tracks">${track("0", "The night it tried to escape")}${track("1", "Woken once")}${track("2", "Woken twice")}${track("3", "Woken three times")}</ol></div>${verdict()}`;

/* ---------- What can't be undone ---------- */
const moves: [id: string, label: string, glyph: Icon][] = [
  ["send", "Send the order", "send"],
  ["lose", "Lose the camera", "cloud"],
  ["again", "Order it again", "redo"],
  ["cancel", "Call it off", "cross"],
  ["rewind", "Rewind the AI", "undo"],
  ["yes", "Lab: it moved", "check"],
  ["no", "Lab: it never did", "stop"],
];
const books = `<div class="books"><div class="books-now"><div class="budget" role="img" data-budget><i data-part="spent"></i><i data-part="held"></i><i data-part="free"></i></div><ul class="budget-key"><li class="k-spent"><i></i><b data-n="spent"></b> used</li><li class="k-held"><i></i><b data-n="held"></b> in doubt</li><li class="k-free"><i></i><b data-n="free"></b> left</li></ul><ol class="trail" data-trail aria-hidden="true"></ol></div><div class="movebox">${moves.map(([id, l, g]) => button(l, `data-move="${id}"`, g)).join("")}${button("Start over", "data-restart", "redo", "quiet")}</div></div>${verdict()}
<div class="hex"><div class="hex-head"><h4>Now play the AI, and cover it up</h4><p>This is the record, all <b data-n="size"></b> bytes of it. ${escape("Touch one to change it, and see if anybody notices.")}</p></div><div class="file" data-file aria-hidden="true"></div><div class="hex-foot"><p class="replay" data-replay role="status"></p><div class="btnrow">${button("Flip every bit", "data-every", "bolt", "go")}${button("Cut off the last entry", "data-cut", "cross")}${button("Mend it", "data-mend", "redo")}</div></div></div>`;

export const stop: Chapter = {
  id: "stop",
  nav: "Stop",
  label: "Stop it, and rewind it",
  hue: "#72e6c0",
  art: "stop",
  title: "Switch it off, *and load an earlier save*.",
  thesis: "When the helpers say stop, the AI is put under like a patient before surgery, in the middle of a thought. Then you load a save from before the trouble began. It doesn’t remember that anything happened. You have the whole record.",
  sections: [
    {
      id: "saves",
      eyebrow: "Save and rewind",
      title: "Load a save from *before it got the message*.",
      body: figure({
        name: "saves",
        todo: "It tried to escape. Go back to a save, and let it live the night three more times",
        kind: "live",
        source: "DecoderModel::restore_checkpoint",
        body: saves,
      }),
    },
    fleet,
    {
      id: "after",
      eyebrow: "What a rewind can’t undo",
      title: "The camera went dark. *Did the arm move?*",
      kicker: "The arm may make 10 moves tonight, and carrying the vial takes 6. You can make the AI forget the order, but not the world, so the books keep count.",
      body:
        figure({ name: "aftermath", todo: "Play the moves in any order. The books decide what they accept", kind: "live", source: "Rights, fa_journal", body: books }) +
        notes([
          ["cloud", "“Don’t know” is an answer", "What nobody can confirm counts as done until somebody finds out."],
          ["undo", "Rewinds are counted", "The number is kept where the model can’t see it. Too many, and it stays under."],
          ["receipt", "The record can’t be touched up", "Change one bit anywhere and it no longer replays."],
        ]),
    },
  ],
};
