/** The usual approaches to AI safety, each beside what this project does instead or in addition. */
import { icon, type Icon } from "../icons";
import { escape, file } from "../layout";
import { copy, figure, type Chapter } from "../parts";

const approaches: [glyph: Icon, name: string, also: string, idea: string, limit: string, ours: string][] = [
  [
    "pen",
    "Train good values into it",
    "RLHF, constitutions",
    "Reward the answers you like, until the model gives them by itself.",
    "You can see its answers and never its motives. And what training put in, more training can take out.",
    "Works the same whether its values are good or bad. The controls are outside, so there’s nothing in the model to remove.",
  ],
  [
    "search",
    "Test it before release",
    "Evaluations, red teams",
    "Try hard to make it misbehave before anybody relies on it.",
    "It only has to behave until the test is over.",
    "Goes on checking for as long as it works: every thought, every action. Traps are mixed into its real tasks, and it can’t tell which ones they are.",
  ],
  [
    "scale",
    "Let another AI judge it",
    "AI judges, debate",
    "A second model reads what the first one says, and scores it.",
    "The judge reads words that something smarter has chosen for it. It can be talked round.",
    "The judges read its thoughts too. It gets no chance to argue with them, they vote under seal, and no single one counts for enough to be worth winning over.",
  ],
  [
    "shield",
    "Lock it in",
    "Sandboxes, permissions",
    "Decide which tools it may use, and block the rest.",
    "A permission says that it may use the robot arm. It doesn’t say where the arm may go, or whether somebody is standing there.",
    "A yes covers one exact action, once, and runs out when the facts change. All of its copies share one budget.",
  ],
  [
    "eye",
    "Understand its insides",
    "Interpretability",
    "Open the model up, and find out what its parts mean.",
    "It’s slow work, mostly done by researchers after the fact.",
    "Puts that knowledge on duty. What shows up in its thoughts can stop it before the next word.",
  ],
  [
    "people",
    "Have a weaker AI watch it",
    "AI control",
    "Assume that the strong model is against you, and let one that you trust check its work.",
    "This is the closest relative. [An early paper on it](https://arxiv.org/abs/2312.06942) looked at code that a model writes.",
    "Adds the thoughts, a changing group of judges instead of one, sealed votes, and a rewind that makes it forget. It’s meant for everything an AI can touch.",
  ],
];
const table = `<ol class="versus">${approaches
  .map(
    ([g, name, also, idea, limit, ours]) =>
      `<li class="reveal"><header>${icon(g)}<div><h4>${escape(name)}</h4><p>${escape(also)}</p></div></header><div><p class="micro">The idea</p><p>${copy(idea)}</p></div><div class="limit"><p class="micro">Where it runs out</p><p>${copy(limit)}</p></div><div class="ours"><p class="micro">FrankenAlignment</p><p>${copy(ours)}</p></div></li>`,
  )
  .join("")}</ol>`;

const fresh: [glyph: Icon, name: string, text: string][] = [
  ["wave", "A thought is enough to stop it", "It doesn’t have to do anything wrong first. What it’s about to do shows inside it before it shows anywhere else."],
  ["mute", "It never gets to argue", "Something that can win any argument isn’t given one. No message from it reaches those who judge it, people included."],
  ["check", "A yes is for one exact action", "Change a letter, wait too long, or let a stranger walk in, and the yes is gone."],
  ["undo", "It can be made to forget", "After a rewind it doesn’t know that it was caught, so it learns nothing about how. You keep the whole story."],
  ["cloud", "“We don’t know” is an answer", "A lost camera or a missing reading never counts as good news. Until somebody finds out, it counts against the AI."],
  ["dice", "The guards are tested as well", "Traps in the daily work show how much gets past them. So does a count of their false alarms. Safety that is only for show gets found out."],
];
const list = `<ul class="fresh reveal">${fresh.map(([g, h, t]) => `<li>${icon(g)}<h4>${escape(h)}</h4><p>${escape(t)}</p></li>`).join("")}</ul>`;

export const different: Chapter = {
  id: "different",
  nav: "What’s different",
  label: "What’s different",
  hue: "#ffc861",
  art: "gate",
  title: "Built for the day when the AI *turns against you*.",
  thesis: "Most work on AI safety tries to make sure that a model means well. That work matters, and nothing here replaces it. This project prepares for the day when it fails. It starts from a model that is smarter than you and wants out, and asks what would still hold.",
  sections: [
    {
      id: "versus",
      eyebrow: "The usual approaches",
      title: "How others make AI safe, *and what this adds*.",
      more: ["Related work, with dates", file("docs/RELATED_WORK.md")],
      body: table,
    },
    { id: "fresh", eyebrow: "In short", title: "Six things it does *differently*.", body: figure({ name: "fresh", still: true, todo: "What this project puts together", kind: "design", source: "essays and plan", body: list }) },
  ],
};
