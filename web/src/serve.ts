/** Serves out/ the way the Worker does. PORT chooses the port; 0 takes any free one. */
import { existsSync, statSync } from "node:fs";
import { join, normalize, resolve } from "node:path";

const out = resolve(import.meta.dir, "../out");
const find = (path: string) => {
  const target = normalize(join(out, decodeURIComponent(path)));
  if (!target.startsWith(out)) return undefined;
  if (existsSync(target) && statSync(target).isFile()) return target;
  const index = join(target, "index.html");
  return existsSync(index) ? index : undefined;
};
export const serve = (port = 0) =>
  Bun.serve({
    port,
    fetch(request) {
      const found = find(new URL(request.url).pathname);
      return found
        ? new Response(Bun.file(found))
        : new Response(Bun.file(join(out, "404.html")), { status: 404 });
    },
  });
if (import.meta.main) console.log(`http://localhost:${serve(Number(process.env.PORT ?? 8788)).port}/`);
