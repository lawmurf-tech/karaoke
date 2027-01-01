import type { Cell } from '../chart/lyrics';
import { fillX } from '../chart/lyrics';
import { noise } from './scenes';

/** From cyan to orange, all light enough to read over a dark picture. */
export const RAINBOW = ['#5ce1ff', '#8f9bff', '#e07bff', '#ff7ab8', '#ffb45c'] as const;

/** White light would hardly be seen around white words, so they shine in blue. */
export function shine(color: string): string {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color);
  return m && Math.min(...m.slice(1).map((x) => parseInt(x, 16))) > 225 ? '#4db8ff' : color;
}

export type Spark = { x: number; y: number; r: number; alpha: number; n: number };
const EVERY = 42,
  LIFE = 720;

/** Whether anything still moves, so that the picture has to be drawn again. */
export const lively = (cells: readonly Cell[], t: number) =>
  cells.length > 0 && t >= cells[0].a && t <= cells[cells.length - 1].b + LIFE;

/**
 * Sparks thrown off by the words while they are sung. They depend only on the time in the song, so
 * pausing holds them in the air and jumping leaves none behind. Distances are in text sizes, `x`
 * from the start of the row and `y` from the middle of the text, downwards.
 */
export function sparks(cells: Cell[], t: number, size: number): Spark[] {
  const out: Spark[] = [];
  if (!lively(cells, t)) return out;
  for (let n = Math.max(0, Math.ceil((t - LIFE) / EVERY)); n * EVERY <= t; n++) {
    const born = n * EVERY;
    if (!cells.some((c) => born >= c.a && born < c.b)) continue;
    const age = (t - born) / LIFE,
      a = noise(n),
      b = noise(n + 0.37);
    out.push({
      x: fillX(cells, born) + size * (0.9 * (a - 0.35) * age),
      y: size * ((b - 0.5) * 0.7 - age * (0.25 + 0.55 * a) + age * age * 0.45),
      r: size * (0.028 + 0.04 * b) * (1 - age * 0.7),
      alpha: (1 - age) ** 1.4,
      n,
    });
  }
  return out;
}

/** How bright the light at the word being sung is: it goes out during breaths. */
export function headlight(cells: readonly Cell[], t: number): number {
  let best = 0;
  for (const c of cells) {
    const d = t < c.a ? c.a - t : t > c.b ? t - c.b : 0;
    best = Math.max(best, 1 - d / 140);
  }
  return best;
}
