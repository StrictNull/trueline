/** `alert-dialog` becomes `Alert dialog`. */
export const title = (name: string) => name[0]!.toUpperCase() + name.slice(1).replaceAll("-", " ");
export const camel = (name: string) => name.replace(/-(.)/g, (_, letter: string) => letter.toUpperCase());

/** Files by their name: `design/examples/button.tsx` becomes `button`. */
export const byName = <T>(files: Record<string, T>): Record<string, T> =>
  Object.fromEntries(Object.entries(files).map(([path, file]) => [path.split("/").pop()!.replace(/\.\w+$/, ""), file]));
