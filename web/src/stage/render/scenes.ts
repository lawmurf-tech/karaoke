import type { Backdrop } from '@/lib/api/types';

/** Animated stage backgrounds. They are drawn here, so there is nothing to download. */
export const SCENES = ['aurora', 'stars', 'synthwave', 'bokeh'] as const;
export type Scene = (typeof SCENES)[number];
export const isScene = (b: Backdrop): b is Scene => (SCENES as readonly string[]).includes(b);
/** All choices, in the order of the menus. */
export const BACKDROPS: readonly Backdrop[] = ['video', 'cover', ...SCENES, 'color', 'black'];

/** Canvas width in pixels. Soft pictures are drawn small and stretched, which costs little. */
export const sceneWidth = (s: Scene, width: number) =>
  Math.round(Math.min(width, s === 'aurora' ? 240 : s === 'bokeh' ? 480 : 960));

/** A fixed number from 0 to 1 for every `n`. */
export function noise(n: number): number {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
}

/**
 * How strongly the picture answers the beat: 1 on the beat, fading to 0. It only makes lights a
 * little larger; the whole screen never flashes.
 */
export function pulse(beats: readonly number[], ms: number): number {
  let a = 0,
    b = beats.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (beats[m] <= ms) a = m + 1;
    else b = m;
  }
  return a ? Math.exp(-(ms - beats[a - 1]) / 260) : 0;
}

type G = CanvasRenderingContext2D;
function glow(g: G, x: number, y: number, r: number, color: string, alpha: number) {
  const f = g.createRadialGradient(x, y, 0, x, y, r);
  f.addColorStop(0, `hsl(${color} / ${alpha})`);
  f.addColorStop(1, `hsl(${color} / 0)`);
  g.fillStyle = f;
  g.fillRect(x - r, y - r, r * 2, r * 2);
}

function aurora(g: G, w: number, h: number, t: number, beat: number) {
  g.fillStyle = '#050817';
  g.fillRect(0, 0, w, h);
  g.globalCompositeOperation = 'lighter';
  const d = Math.max(w, h);
  for (const [i, hue] of [165, 200, 265, 310, 185].entries()) {
    const a = t * (0.07 + i * 0.016) + i * 2.1;
    glow(
      g,
      w * (0.5 + 0.48 * Math.sin(a)),
      h * (0.4 + 0.36 * Math.cos(a * 1.27 + i)),
      d * (0.4 + 0.06 * Math.sin(a * 1.9) + beat * 0.025),
      `${hue + 14 * Math.sin(t * 0.1 + i)} 85% 52%`,
      0.42,
    );
  }
}

function stars(g: G, w: number, h: number, t: number, beat: number) {
  g.fillStyle = '#03040c';
  g.fillRect(0, 0, w, h);
  const d = Math.max(w, h);
  g.globalCompositeOperation = 'lighter';
  glow(g, w * 0.25, h * 0.3, d * 0.5, '258 80% 50%', 0.4);
  glow(g, w * 0.8, h * 0.7, d * 0.45, '205 85% 48%', 0.34);
  for (let i = 0; i < 420; i++) {
    // Each star flies towards the viewer and then starts again somewhere else.
    const way = noise(i) + t * 0.045,
      z = 1 - (way % 1),
      turn = i * 7 + Math.floor(way) * 1013,
      x = w / 2 + ((noise(turn + 1) - 0.5) * d * 0.5) / (z + 0.06),
      y = h / 2 + ((noise(turn + 2) - 0.5) * d * 0.5) / (z + 0.06);
    if (x < 0 || x > w || y < 0 || y > h) continue;
    const near = 1 - z;
    g.globalAlpha = Math.min(1, near * 2.5) * (0.6 + 0.45 * noise(i + 3));
    g.fillStyle = ['#ffffff', '#bcd4ff', '#ffd9f2'][i % 3];
    g.beginPath();
    g.arc(x, y, (w / 1280) * (0.9 + near * near * 3 + beat * near * 0.8), 0, 7);
    g.fill();
  }
}

function synthwave(g: G, w: number, h: number, t: number, beat: number) {
  const line = h * 0.56,
    sky = g.createLinearGradient(0, 0, 0, line);
  sky.addColorStop(0, '#0a0420');
  sky.addColorStop(0.65, '#3b0b5c');
  sky.addColorStop(1, '#b5257d');
  g.fillStyle = sky;
  g.fillRect(0, 0, w, line + 1);
  for (let i = 0; i < 70; i++) {
    g.globalAlpha = 0.3 + 0.5 * Math.abs(Math.sin(t * 0.6 + i));
    g.fillStyle = '#fff';
    const s = (w / 1280) * (1 + noise(i + 9) * 1.4);
    g.fillRect(noise(i) * w, noise(i + 500) * line * 0.7, s, s);
  }
  g.globalAlpha = 1;
  const r = Math.min(w * 0.17, h * 0.27),
    top = line - r * 1.35;
  glow(g, w / 2, line - r * 0.35, r * (2.1 + beat * 0.15), '325 95% 60%', 0.5);
  g.save();
  g.beginPath();
  g.arc(w / 2, line - r * 0.35, r, 0, 7);
  g.clip();
  const sun = g.createLinearGradient(0, top, 0, line);
  sun.addColorStop(0, '#ffe66b');
  sun.addColorStop(0.55, '#ff7a59');
  sun.addColorStop(1, '#ff2f9a');
  // Strips become thinner towards the horizon.
  g.fillStyle = sun;
  const bands = 7,
    low = line - r * 0.75;
  g.fillRect(w / 2 - r, top, r * 2, low - top);
  for (let i = 0; i < bands; i++) {
    const y = low + ((line - low) * i) / bands,
      gap = ((line - low) / bands) * (0.22 + i * 0.07);
    g.fillRect(w / 2 - r, y + gap, r * 2, (line - low) / bands - gap);
  }
  g.restore();
  const floor = g.createLinearGradient(0, line, 0, h);
  floor.addColorStop(0, '#2a0845');
  floor.addColorStop(1, '#07020f');
  g.fillStyle = floor;
  g.fillRect(0, line, w, h - line);
  g.strokeStyle = '#35e0ff';
  g.lineWidth = Math.max(1, w / 900);
  for (let i = -16; i <= 16; i++) {
    g.globalAlpha = 0.42;
    g.beginPath();
    g.moveTo(w / 2 + i * w * 0.035, line);
    g.lineTo(w / 2 + i * w * 0.3, h);
    g.stroke();
  }
  for (let i = 0; i < 14; i++) {
    const z = (i + 1 - ((t * 0.55) % 1)) / 14,
      y = line + (h - line) * (0.07 / (z + 0.07) - 0.065) * 1.07;
    g.globalAlpha = Math.min(0.75, (1 - z) * 0.8 + beat * 0.12);
    g.beginPath();
    g.moveTo(0, y);
    g.lineTo(w, y);
    g.stroke();
  }
  g.globalAlpha = 1;
  glow(g, w / 2, line, w * 0.5, '315 95% 65%', 0.2);
}

function bokeh(g: G, w: number, h: number, t: number, beat: number) {
  const f = g.createLinearGradient(0, 0, w, h);
  f.addColorStop(0, '#1a0b2e');
  f.addColorStop(1, '#0a1230');
  g.fillStyle = f;
  g.fillRect(0, 0, w, h);
  g.globalCompositeOperation = 'lighter';
  for (let i = 0; i < 34; i++) {
    const speed = 0.012 + noise(i + 40) * 0.022,
      up = (noise(i + 80) + t * speed) % 1,
      r = Math.max(w, h) * (0.018 + noise(i + 120) * 0.05) * (1 + beat * 0.07),
      x = w * (noise(i) + 0.035 * Math.sin(t * 0.3 + i)),
      y = h * (1.15 - up * 1.3),
      hue = [330, 35, 275, 200][i % 4];
    g.fillStyle = `hsl(${hue} 90% 64% / ${0.1 + 0.16 * Math.sin(up * Math.PI)})`;
    g.beginPath();
    g.arc(x, y, r, 0, 7);
    g.fill();
    glow(g, x, y, r * 1.7, `${hue} 90% 60%`, 0.1);
  }
}

const DRAW = { aurora, stars, synthwave, bokeh };
/** Draws one picture; `t` in seconds. The same values always give the same picture. */
export function drawScene(s: Scene, g: G, w: number, h: number, t: number, beat = 0) {
  g.globalCompositeOperation = 'source-over';
  g.globalAlpha = 1;
  DRAW[s](g, w, h, t, beat);
  g.globalCompositeOperation = 'source-over';
  g.globalAlpha = 1;
}
