import { type RefObject, useEffect, useRef } from "react";

export const REST = 0.55;
export const RANGE = { min: 0.04, max: 0.98 };
const POINTS = 18;

/**
 * A weight on a string. The weight follows the hand, the top of the string slides after it, and the
 * string rings like a plucked one when it comes to rest. Everything is written straight to the page,
 * because React has nothing to decide between two frames.
 */
export function usePlumbLine(root: RefObject<HTMLElement | null>, handle: RefObject<HTMLElement | null>) {
  const line = useRef({ goal: REST, move: (_to: number, _by: "hand" | "key") => {} });

  useEffect(() => {
    const hero = root.current;
    const bob = handle.current;
    if (!hero || !bob) return;
    const still = matchMedia("(prefers-reduced-motion: reduce)");
    let [bottom, top, topSpeed, goal, bow, bowSpeed] = [REST, REST, 0, REST, 0, 0];
    let [direct, frame, last] = [false, 0, 0];

    const draw = () => {
      const [w, h] = [hero.clientWidth, hero.clientHeight];
      const edge = Array.from({ length: POINTS + 1 }, (_, i) => {
        const s = i / POINTS;
        const x = (top + (bottom - top) * s) * w + Math.sin(Math.PI * s) * bow + Math.sin(3 * Math.PI * s) * bow * 0.18;
        return [x, s * h] as const;
      });
      const at = (shift: number, points: typeof edge) => points.map(([x, y]) => `${(x + shift).toFixed(1)}px ${y.toFixed(1)}px`);
      hero.style.setProperty("--true-side", `polygon(0 0, ${at(0, edge).join(",")}, 0 100%)`);
      hero.style.setProperty("--string", `polygon(${[...at(-1, edge), ...at(1, edge.toReversed())].join(",")})`);
      hero.style.setProperty("--line", bottom.toFixed(4));
      bob.style.setProperty("--lean", `${(((top - bottom) * w) / h) * 40}deg`);
      bob.setAttribute("aria-valuenow", String(Math.round(bottom * 100)));
    };

    const step = (now: number) => {
      // Fixed small steps, so a slow frame cannot make the string explode.
      let left = Math.min(now - last, 48) / 1000;
      last = now;
      const w = hero.clientWidth;
      for (; left > 0; left -= 0.004) {
        const dt = Math.min(left, 0.004);
        const before = bottom;
        bottom = direct ? goal : bottom + (goal - bottom) * (1 - Math.exp(-dt * 14));
        topSpeed += ((bottom - top) * 260 - topSpeed * 19) * dt;
        top += topSpeed * dt;
        // The string is pulled by how unevenly its two ends move.
        const pull = ((bottom - before) / dt - topSpeed) * w * 9;
        bowSpeed += (-pull - bow * 2600 - bowSpeed * 7) * dt;
        bow += bowSpeed * dt;
      }
      draw();
      const resting = Math.abs(goal - bottom) + Math.abs(top - bottom) < 0.0004 && Math.abs(bow) < 0.3 && Math.abs(bowSpeed) < 8;
      frame = resting ? 0 : requestAnimationFrame(step);
      if (resting) {
        [bottom, top, topSpeed, bow, bowSpeed] = [goal, goal, 0, 0, 0];
        draw();
      }
    };

    line.current.move = (to, by) => {
      goal = line.current.goal = Math.min(RANGE.max, Math.max(RANGE.min, to));
      direct = by === "hand";
      if (still.matches) {
        [bottom, top] = [goal, goal];
        draw();
      } else if (!frame) {
        last = performance.now();
        frame = requestAnimationFrame(step);
      }
    };

    // The opening sweep is CSS, so it does not wait for this script. The string rings when it lands.
    const land = () => {
      hero.dataset.ready = "";
      if (still.matches || frame) return draw();
      bowSpeed = 900;
      last = performance.now();
      frame = requestAnimationFrame(step);
    };
    const sweep = hero.getAnimations().find((a) => a instanceof CSSAnimation);
    if (sweep && sweep.playState === "running") sweep.finished.then(land, () => {});
    else land();

    const resize = new ResizeObserver(() => hero.dataset.ready !== undefined && !frame && draw());
    resize.observe(hero);
    return () => {
      resize.disconnect();
      cancelAnimationFrame(frame);
    };
  }, [root, handle]);

  return line;
}
