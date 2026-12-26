import { icon } from "./icons";

export const origin = "https://franken-alignment.org";
export const repo = "https://github.com/Dicklesworthstone/franken_alignment";
export const essay = {
  control: "https://github.com/Dicklesworthstone/some_thoughts_on_ai_alignment",
  memory: "https://github.com/Dicklesworthstone/llm_introspective_compression_and_metacognition",
};
export const file = (path: string) => `${repo}/blob/main/${path}`;
export const plan = file("COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md");
export const NAME = "FrankenAlignment";
export const escape = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

/** The model in the middle, and the ring around it that it does not control. */
export const mark = `<svg class="mark" viewBox="0 0 34 34" aria-hidden="true"><path class="ring" d="M11.200 5.200A13.200 13.200 0 0 0 11.200 28.800M22.800 5.200A13.200 13.200 0 0 1 22.800 28.800"/><path class="gem" d="M17 4.500 22.600 14 17 29.500 11.400 14z"/><path class="facet" d="M11.400 14H22.600M17 4.500V29.500"/></svg>`;

export interface Shell {
  title: string;
  path: string;
  body: string;
  description?: string;
  /** The middle of the header: the chapters of the home page, or the site's sections. */
  nav?: string;
  /** The page's styles, and the scripts that only it has. */
  head: string;
  solid?: boolean;
  /** The page's share cards with their content hashes, the second one for X, and what they show. */
  share: { src: string; wide: string; alt: string };
  version: (file: string) => string;
}

const site = (path: string) =>
  [
    ["/", "Overview"],
    ["/#how", "How it works"],
    ["/#scenarios", "Scenarios"],
    ["/#different", "What’s different"],
    ["/lab/", "The lab"],
    ["/ideas/", "The ideas"],
  ]
    .map(([to, label]) => `<a href="${to}"${path === to ? ' aria-current="page"' : ""}>${label}</a>`)
    .join("");

export const DESCRIPTION =
  "A control system for AI that is smarter than we are. It reads the AI’s thoughts, checks every action before it happens, and can switch it off and rewind it. See it hold in four scenarios, live in your browser.";

export function shell(o: Shell) {
  const description = o.description ?? DESCRIPTION;
  const full = o.path === "/" ? o.title : `${o.title} · ${NAME}`;
  const url = origin + o.path;
  const meta: [string, string, string][] = [
    ["name", "description", description],
    ["property", "og:type", "website"],
    ["property", "og:site_name", NAME],
    ["property", "og:title", full],
    ["property", "og:description", description],
    ["property", "og:url", url],
    ["property", "og:image", origin + o.share.src],
    ["property", "og:image:type", "image/jpeg"],
    ["property", "og:image:width", "1200"],
    ["property", "og:image:height", "630"],
    ["property", "og:image:alt", o.share.alt],
    ["name", "twitter:card", "summary_large_image"],
    ["name", "twitter:title", full],
    ["name", "twitter:description", description],
    ["name", "twitter:image", origin + o.share.wide],
    ["name", "twitter:image:alt", o.share.alt],
  ];
  const nav = o.nav ?? site(o.path);
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="theme-color" content="#060914"><title>${escape(full)}</title>${meta
    .map(([kind, key, value]) => `<meta ${kind}="${key}" content="${escape(value)}">`)
    .join("")}<link rel="canonical" href="${url}"><link rel="icon" href="/icon.svg" type="image/svg+xml"><link rel="preload" href="/fonts/inter-latin.woff2" as="font" type="font/woff2" crossorigin>${o.head}<script type="module" src="${o.version("/site.js")}"></script></head>
<body${o.solid ? ' class="solid"' : ""}><a class="skip" href="#main">Skip to content</a><header class="top"><div class="bar"><a href="/" class="brand">${mark}<span>Franken<b>Alignment</b></span></a><nav class="chapters" aria-label="${o.nav ? "Chapters" : "Site"}">${nav}</nav><div class="tools"><a class="btn go sm" href="${repo}">GitHub${icon("out")}</a><details class="menu"><summary aria-label="Menu">${icon("menu")}</summary><nav aria-label="Menu">${nav}${o.nav ? '<a href="/ideas/">All 38 ideas</a>' : ""}<a class="btn go" href="${repo}">GitHub${icon("out")}</a></nav></details></div></div><span class="progress" aria-hidden="true"><i></i></span></header>
<main id="main">${o.body}</main><footer class="end"><div class="wrap"><a href="/" class="brand">${mark}<span>Franken<b>Alignment</b></span></a><a href="/lab/">The lab</a><a href="/ideas/">The ideas</a><a href="${essay.control}">Essay, 2024</a><a href="${essay.memory}">Essay, 2025</a><a href="${plan}">The plan</a><a href="${file("IMPLEMENTATION_STATUS.md")}">Status</a><a href="${repo}">Source</a><a href="/licenses.txt">Licenses</a></div></footer></body></html>`;
}
