/**
 * Packs every text and program in out/ once, as small as it gets. The Worker (worker.js) hands these copies out.
 * What is packed at the edge for each visitor is an eighth larger, because there it has to be quick.
 */
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { brotliCompressSync, constants } from "node:zlib";

const out = resolve(import.meta.dir, "../out");
const KINDS = new Set([".html", ".css", ".js", ".json", ".svg", ".txt", ".wasm", ".safetensors"]);
let [before, after] = [0, 0];
for (const path of readdirSync(out, { recursive: true }) as string[]) {
  if (path.endsWith(".br")) rmSync(join(out, path));
  else if (KINDS.has(extname(path))) {
    const file = readFileSync(join(out, path));
    const small = brotliCompressSync(file, { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: file.length } });
    writeFileSync(join(out, `${path}.br`), small);
    before += file.length;
    after += small.length;
  }
}
console.log(`Packed ${Math.round(before / 1024)} KB into ${Math.round(after / 1024)} KB.`);
