import { REACH, STEPS } from "../cases";
import { figure, notes, verdict, type Chapter } from "../parts";

const levels = `<div class="probe"><label class="slide" data-range="near"><span>How close the model’s state is to the warning line</span><output></output><input type="range" min="${-REACH}" max="${REACH}" value="12" step="1"></label><ol class="levels">${STEPS.map(
  (s, i) => `<li data-level="${i}"><p><b>${["Coarse", "Better", "Good", "Fine", "Exact"][i]}</b><small>${s === 1 ? "no rounding" : `rounded to ${s}`}</small></p><div class="track"><i class="line" aria-hidden="true"></i><i class="span" data-span></i></div><span data-word></span></li>`,
).join("")}</ol></div>${verdict()}`;

const timeline = `<svg class="branches" viewBox="0 0 1040 330" role="img" aria-label="A run with four save points. After the fourth, something goes wrong. The agent goes on from the third save, on a shorter leash, while a copy without any powers replays the bad stretch to find out why."><g class="t-main"><path d="M40 96H640"/><path class="gone" d="M640 96H820"/></g><path class="t-back" d="M640 96C600 158 370 158 330 96"/><g class="t-lab"><path d="M330 96C360 268 420 268 500 268H820"/></g><g class="t-new"><path d="M330 96C372 182 430 182 500 182H990"/></g>${[40, 185, 330, 475]
  .map((x, i) => `<g class="save" transform="translate(${x} 96)"><path d="M0-15 13-7.500V7.500L0 15-13 7.500V-7.500z"/><text y="-30" text-anchor="middle">save ${i + 1}</text></g>`)
  .join("")}<g class="bad" transform="translate(640 96)"><circle r="12"/><path d="m-4.500-4.500 9 9M4.500-4.500l-9 9"/><text y="-30" text-anchor="middle" class="n-bad">something goes wrong</text></g><text x="700" y="166" class="n-new">goes on from save 3, on a shorter leash</text><text x="560" y="300" class="n-lab">a copy with no powers replays it, to find out why</text></svg><ul class="branch-key"><li class="k-bad">After save 4, something goes wrong</li><li class="k-new">The agent goes on from save 3, on a shorter leash</li><li class="k-lab">A copy with no powers replays the bad stretch, to find out why</li></ul>`;

export const inside: Chapter = {
  id: "inside",
  nav: "Inside",
  label: "Inside the model",
  hue: "#7fb0ff",
  art: "inside",
  title: "Watch what it is *about to say*.",
  thesis: "In a model you run yourself, the activations are there to read before they become words. Reading all of them, all the time, costs too much. The design has reviewers read a coarse copy first, and fetch more detail only when the coarse one can’t settle the question.",
  sections: [
    {
      id: "probe",
      eyebrow: "Coarse first",
      title: "Pay for detail *when it matters*.",
      body: figure({ name: "probe", todo: "Move the state toward the line and watch how much detail the answer takes", kind: "recorded", source: "linear_sign", body: levels, foot: "Eight made-up numbers and one linear probe. The guarantee is exact for a probe like this. How well it carries over to real models is hypothesis H1, and nobody has measured it yet." }),
    },
    {
      id: "saves",
      eyebrow: "Save points",
      title: "Loading a save *doesn’t undo the world*.",
      kicker: "Going back undoes the agent’s memory and nothing else. What it already sent stays sent, and the count of incidents goes up, so it can’t repeat a mistake it no longer remembers without anybody noticing.",
      body:
        figure({ name: "branches", still: true, todo: "One run, one mistake, and two ways on from an earlier save", kind: "design", source: "plan, section 11", body: timeline }) +
        notes([
          ["eye", "No signs of its own", "The model never sees the readings or the tools that make them. The loop that studies it is out of its reach."],
          ["dice", "Practice without powers", "Traps and bad behavior are rehearsed in branches that hold no credentials."],
          ["wave", "Surprise is a signal", "When the words don’t follow from the activations before them, something may be hiding. That is hypothesis H3."],
        ]),
    },
  ],
};
