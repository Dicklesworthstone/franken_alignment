/** What every page does: the line that shows how far down it is, and the menu on small screens. */
const bar = document.querySelector(".progress i");
let queued = 0;
function scrolled() {
  queued = 0;
  document.body.classList.toggle("scrolled", scrollY > 24);
  const room = document.documentElement.scrollHeight - innerHeight;
  if (bar) bar.style.transform = `scaleX(${room > 0 ? Math.min(1, scrollY / room) : 0})`;
}
addEventListener("scroll", () => (queued ||= requestAnimationFrame(scrolled)), { passive: true });
scrolled();

const menu = document.querySelector(".menu");
addEventListener("click", (event) => {
  if (menu.open && (!menu.contains(event.target) || event.target.closest("a"))) menu.open = false;
});
addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || !menu.open) return;
  menu.open = false;
  menu.querySelector("summary").focus();
});
