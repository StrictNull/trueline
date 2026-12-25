import { type RefObject, useEffect, useState, useSyncExternalStore } from "react";

const MORE = "(prefers-contrast: more)";

/** Whether the visitor has asked their device for more contrast. */
export const useMoreContrast = () =>
  useSyncExternalStore(
    (listener) => {
      const query = matchMedia(MORE);
      query.addEventListener("change", listener);
      return () => query.removeEventListener("change", listener);
    },
    () => matchMedia(MORE).matches,
    () => false,
  );

type Pair = { color: string; on: string };

/** Measures the pairs as this page shows them while it wears another look. Nothing without one, because the check measured those. */
export function useMeasured(root: RefObject<HTMLElement | null>, pairs: readonly Pair[], look: string | undefined, mode: string) {
  const [ratios, setRatios] = useState<number[]>();
  useEffect(() => {
    if (!look) return setRatios(undefined);
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 1;
    const pen = canvas.getContext("2d", { willReadFrequently: true });
    if (!pen || !root.current) return;
    const style = getComputedStyle(root.current);
    /** Paints the colours on top of each other, the way the browser does, and gives how light the result is. */
    const light = (...names: string[]) => {
      for (const name of names) {
        pen.fillStyle = style.getPropertyValue(name);
        pen.fillRect(0, 0, 1, 1);
      }
      const [r, g, b] = [...pen.getImageData(0, 0, 1, 1).data].map((v) => {
        const c = v / 255;
        return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    };
    setRatios(
      pairs.map(({ color, on }) => {
        const [a, b] = [light("--background", on, color), light("--background", on)];
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      }),
    );
  }, [root, pairs, look, mode]);
  return ratios;
}
