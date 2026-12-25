import { type Build, type Source, loadEngine } from "./engine";

/** What the editor shows. The files are left out, because they are large and only needed at the end. */
export type Design = Omit<Build, "files">;

/** The Tailwind stylesheet as plain variables, for a page whose Tailwind has already run. */
function variables(css: string) {
  const [from, to] = [css.indexOf("@theme static"), css.indexOf("@utility")];
  return css.slice(from, to < 0 ? undefined : to).replace("@theme static", ":root");
}

const tasks = {
  design: async (source: Source): Promise<Design> => {
    const { files: _, css, ...rest } = (await loadEngine()).build(source);
    return { ...rest, css: variables(css) };
  },
  presets: async () => (await loadEngine()).presets(),
  formats: async () => (await loadEngine()).formats(),
  exportTo: async (format: string, source: Source) => (await loadEngine()).exportTo(format, source),
};
export type Tasks = typeof tasks;
export type Question = { [K in keyof Tasks]: { id: number; task: K; input: Parameters<Tasks[K]> } }[keyof Tasks];
export type Answer = { id: number; result: unknown } | { id: number; error: string };

addEventListener("message", async ({ data }: MessageEvent<Question>) => {
  const run = tasks[data.task] as (...input: unknown[]) => Promise<unknown>;
  const answer: Answer = await run(...data.input).then(
    (result) => ({ id: data.id, result }),
    (error: Error) => ({ id: data.id, error: error.message }),
  );
  postMessage(answer);
});
