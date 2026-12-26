/** The behaviour of the home page and the lab: entrances, the chapter marker, and figures that load as they come near. */
import { figures } from "virtual:figures";
import { places } from "virtual:lab";

/**
 * Whether a new version of the site has gone out since this page was opened. Its other parts are gone then,
 * and loading the page again gets the new ones. Says so once a minute at most, so that a page can't go on
 * reloading while the new version is still spreading.
 */
async function outdated() {
  try {
    if (Date.now() - Number(sessionStorage.getItem("renewed")) < 60_000) return false;
    const page = await fetch(location.pathname, { cache: "no-store" });
    if (!page.ok || (await page.text()).includes(new URL(import.meta.url).pathname)) return false;
    sessionStorage.setItem("renewed", String(Date.now()));
    return true;
  } catch {
    return false;
  }
}
let renewal: Promise<boolean> | undefined;

// A link to a scenario opens it, before its figure is there (figures/scenes.ts).
const linked = location.hash.length > 1 && document.getElementById(location.hash.slice(1));
if (linked && linked.classList.contains("scene")) for (const s of document.querySelectorAll(".scene")) s.classList.toggle("on", s === linked);
// The figures used to be on the home page. A link to one of them still finds it.
if (location.pathname === "/" && !linked && places.includes(location.hash.slice(1))) location.replace(`/lab/${location.hash}`);

async function mount(el: HTMLElement) {
  const load = figures[el.dataset.fig!];
  if (!load) return;
  try {
    await (await load()).default(el);
    el.dataset.ready = "";
  } catch (error) {
    // Its script, or the engine that answers it, may have gone with the version this page came from.
    if (await (renewal ??= outdated())) return location.reload();
    console.error(`Figure ${el.dataset.fig} did not start`, error);
    const note = document.createElement("p");
    note.className = "failed";
    note.textContent = "This part didn’t load. Reloading the page usually fixes it.";
    el.append(note);
  }
}

// The opening is on the screen. The chapters are laid out now, one at a time. From then on the browser knows how high
// each one is, and a chapter that is far from the screen sleeps: nothing in it is styled, laid out, painted or moved.
const quick = document.documentElement.classList;
const parts = [...document.querySelectorAll(".chapter")];
const unlaid = quick.contains("quick") ? [...parts] : [];
const wake = (some = parts) => {
  for (const c of some) c.classList.add("laid");
};
const rest = new IntersectionObserver(
  (entries) => {
    for (const e of entries) e.target.classList.toggle("laid", e.isIntersecting);
  },
  { rootMargin: "1400px 0px" },
);
let quiet = 0;
/** Everything is awake for as long as heights may change or a jump is on its way, and a while longer. */
const stir = (ms: number) => {
  clearTimeout(quiet);
  rest.disconnect();
  wake(unlaid.length ? unlaid.splice(0) : parts);
  quick.add("quick");
  quick.remove("first");
  quiet = window.setTimeout(() => {
    for (const c of parts) rest.observe(c);
  }, ms);
};
const next = () => {
  wake(unlaid.splice(0, 1));
  if (unlaid.length) setTimeout(next, 30);
  else void document.fonts.ready.then(() => stir(1000));
};
requestAnimationFrame(() => setTimeout(next, 30));
addEventListener("click", (e) => (e.target as Element).closest('a[href*="#"]') && stir(3000), { capture: true });
let width = innerWidth;
addEventListener("resize", () => {
  // On a phone the height changes whenever the address bar comes and goes. That moves no line.
  if (width !== (width = innerWidth)) stir(1000);
});

const near = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      near.unobserve(e.target);
      void mount(e.target as HTMLElement);
    }
  },
  { rootMargin: "900px 0px" },
);
for (const el of document.querySelectorAll<HTMLElement>("[data-fig]")) near.observe(el);

// The small model takes a phone two seconds to fetch. It sets out as soon as somebody reads on past the opening.
const on = new IntersectionObserver(
  ([e]) => {
    if (!e!.isIntersecting) return;
    on.disconnect();
    // What fails here is asked for again by the figure that needs it.
    import("../figures/live").then(({ allRuns }) => allRuns([])).catch(() => {});
  },
  { rootMargin: "0px 0px -50% 0px" },
);
if (parts[0] && !(navigator as { connection?: { saveData?: boolean } }).connection?.saveData) on.observe(parts[0]);

const away = new IntersectionObserver((entries) => {
  for (const e of entries) e.target.classList.toggle("away", !e.isIntersecting);
});
for (const el of document.querySelectorAll(".fig")) away.observe(el);

const shown = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      shown.unobserve(e.target);
      e.target.classList.add("seen");
    }
  },
  { rootMargin: "0px 0px -6% 0px", threshold: 0.02 },
);
for (const el of document.querySelectorAll(".reveal")) shown.observe(el);

// Marks the chapter being read in the header.
const spies = [...document.querySelectorAll<HTMLElement>("[data-spy]")];
const chapters = [...document.querySelectorAll<HTMLElement>("[data-chapter]")];
let current = "";
let queued = 0;
const spy = () => {
  queued = 0;
  const line = innerHeight * 0.42;
  const hit = chapters.find((c) => {
    const box = c.getBoundingClientRect();
    return box.top <= line && box.bottom > line;
  });
  const id = hit?.dataset.chapter ?? "";
  if (id === current) return;
  current = id;
  for (const a of spies) {
    if (a.dataset.spy === id) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
};
addEventListener("scroll", () => (queued ||= requestAnimationFrame(spy)), { passive: true });
spy();

for (const button of document.querySelectorAll<HTMLButtonElement>("[data-copy]"))
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(button.dataset.copy!);
      button.textContent = "Copied";
    } catch {
      button.textContent = "Copy failed";
    }
    setTimeout(() => (button.textContent = "Copy"), 1600);
  });
