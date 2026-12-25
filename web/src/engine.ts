/**
 * Talks to the engine: the reference crate, compiled to WebAssembly (web/engine). Works in the page and in Bun.
 *
 * A question and its reply go through a mailbox in the instance's memory, which begins with a sign that is easy to
 * find (engine/src/mailbox.rs).
 */
const SIGN = new TextEncoder().encode("fa-web mailbox/1");

function doorIn(memory: Uint8Array): number {
  for (let at = memory.indexOf(SIGN[0]!); at >= 0; at = memory.indexOf(SIGN[0]!, at + 1)) if (SIGN.every((b, i) => memory[at + i] === b)) return at;
  throw Error("The engine has no mailbox");
}
const bytes = (question: unknown) => new TextEncoder().encode(JSON.stringify(question));
function parsed<T>(text: string): T {
  const reply = JSON.parse(text) as { ok: boolean; why?: string };
  if (!reply.ok) throw Error(reply.why);
  return reply as T;
}
/** Several parts in a row, each with its length before it. */
function packed(parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + 4 + p.length, 0));
  let at = 0;
  for (const p of parts) {
    new DataView(out.buffer).setUint32(at, p.length, true);
    out.set(p, at + 4);
    at += 4 + p.length;
  }
  return out;
}

export class Program {
  private door = 0;
  constructor(private module: WebAssembly.Module) {}

  static async load(source: Response | Promise<Response> | BufferSource): Promise<Program> {
    if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) return new Program(await WebAssembly.compile(source));
    const response = await source;
    if (!response.ok) throw Error(`The engine answered ${response.status}`);
    return new Program(await WebAssembly.compile(await response.arrayBuffer()));
  }

  /** A new instance, and a way to put questions to it. */
  private open() {
    const { exports } = new WebAssembly.Instance(this.module, {});
    const memory = exports.memory as WebAssembly.Memory;
    this.door ||= doorIn(new Uint8Array(memory.buffer));
    const slot = (i: number) => new DataView(memory.buffer).getUint32(this.door + 16 + i * 4, true);
    return (question: Uint8Array) => {
      new Uint8Array(memory.buffer).set(question, slot(0));
      new DataView(memory.buffer).setUint32(this.door + 24, question.length, true);
      (exports.main as (argc: number, argv: number) => number)(0, 0);
      return new TextDecoder().decode(new Uint8Array(memory.buffer, slot(1), slot(3)));
    };
  }
  /** A question and a reply in JSON, with a fresh instance to itself. An answer that isn't one is thrown. */
  json<T>(question: unknown, ...parts: Uint8Array[]): T {
    const text = bytes(question);
    return parsed(this.open()(parts.length ? packed([text, ...parts]) : text));
  }
  /** Many small questions, one after the other, to the same instance. */
  all<T>(questions: unknown[]): T[] {
    const ask = this.open();
    return questions.map((q) => parsed<T>(ask(bytes(q))));
  }
}
