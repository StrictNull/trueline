import { loadEngine } from "@/lib/engine/engine";
import theme from "@/styles/trueline.css?raw";
import type { Finding } from "./findings";

/** The checker that the command line uses, compiled for the browser. It checks against this website's own theme. */
export async function load() {
  const engine = await loadEngine();
  const check = (file: string, source: string): Promise<Finding[]> => engine.check(file, source, theme);
  await check("start.tsx", "");
  return check;
}
