import type { Answer, Question, Tasks } from "./worker";

export type { ExportedFile, Format, Mode, Pair, Preset, Recipe, Source } from "./engine";
export type { Design } from "./worker";

type Waiting = { resolve: (result: never) => void; reject: (error: Error) => void };
const waiting = new Map<number, Waiting>();
let worker: Worker | undefined;
let count = 0;

function start() {
  const next = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  next.addEventListener("message", ({ data }: MessageEvent<Answer>) => {
    const asked = waiting.get(data.id);
    waiting.delete(data.id);
    if ("error" in data) asked?.reject(new Error(data.error));
    else asked?.resolve(data.result as never);
  });
  next.addEventListener("error", () => {
    // The script itself did not load. The next question tries again.
    for (const asked of waiting.values()) asked.reject(new Error("The engine did not load."));
    waiting.clear();
    worker = undefined;
  });
  return next;
}

/** Asks the engine, which runs beside the page. So a slider stays smooth however long an answer takes. */
export function ask<K extends keyof Tasks>(task: K, ...input: Parameters<Tasks[K]>): ReturnType<Tasks[K]> {
  worker ??= start();
  const id = count++;
  worker.postMessage({ id, task, input } as Question);
  return new Promise<never>((resolve, reject) => waiting.set(id, { resolve, reject })) as ReturnType<Tasks[K]>;
}
