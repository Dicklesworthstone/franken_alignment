/** /lab/: every part of the system by itself, to try by hand. */
import { inside } from "./chapters/inside";
import { judge } from "./chapters/judge";
import { limit } from "./chapters/limit";
import { stop } from "./chapters/stop";
import { trust } from "./chapters/trust";
import { watch } from "./chapters/watch";
import { chapter, legend, title, type Chapter } from "./parts";

export const rooms: Chapter[] = [watch, judge, limit, stop, trust, inside];
export const labNav = `<a href="/">Overview</a>${rooms.map((c) => `<a href="#${c.id}" data-spy="${c.id}" style="--tone:${c.hue}"><i aria-hidden="true"></i>${c.nav}</a>`).join("")}`;

export const lab = (still: (name: string) => string) =>
  `<header class="lab-head" data-chapter="top"><div class="wrap"><p class="kick"><span class="joint" aria-hidden="true"></span>The lab</p><h1 class="d2">${title("Try every part *by hand*.")}</h1><p class="lede">Each part of the system, by itself. You play the AI, the helpers, or the person in charge, and the project’s own code decides what happens. If you’re new here, read <a class="txt" href="/">how the parts work together</a> first.</p>${legend}</div></header>${rooms.map((c, i) => chapter(c, i, c.art && still(c.art))).join("")}`;
