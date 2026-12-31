import { motion } from '@/lib/ui/motion';

type Spring = { h: number; v: number };
/** What a painter gets to see. Positions run from 0 to 1. */
export type Bars = {
  g: CanvasRenderingContext2D;
  w: number;
  h: number;
  /** Where the handle is. */
  x: number;
  drag: boolean;
  /** How much the last movement still shakes the bars. */
  kick: number;
  frame: number;
  still: boolean;
  /** Eases the height of a bar; true while it moves. */
  ease: (i: number, to: number) => number;
};
export const PAD = 3;

/** A canvas slider: a handle on a spring, and bars that each have their own. */
export class BarSlider {
  private g: CanvasRenderingContext2D;
  private heights: Spring[] = [];
  private raf = 0;
  private frame = 0;
  private w = 0;
  private h = 0;
  private x = 0;
  private v = 0;
  private kick = 0;
  private moving = false;
  drag = false;
  /** Without a handle: nothing on this slider is chosen. */
  bare = false;
  constructor(
    private canvas: HTMLCanvasElement,
    /** Returns true while it wants more frames of its own. */
    private paint: (b: Bars) => boolean,
    private to: number,
  ) {
    this.g = canvas.getContext('2d')!;
    this.x = to;
  }
  size() {
    const r = this.canvas.getBoundingClientRect(),
      d = devicePixelRatio || 1;
    if (!r.width) return;
    this.w = this.canvas.clientWidth;
    this.h = this.canvas.clientHeight;
    this.canvas.width = Math.round(this.w * d);
    this.canvas.height = Math.round(this.h * d);
    this.g.setTransform(d, 0, 0, d, 0, 0);
    this.heights = [];
    this.wake();
  }
  go(to: number) {
    this.to = to;
    this.wake();
  }
  wake = () => {
    this.raf ||= requestAnimationFrame(this.step);
  };
  stop() {
    cancelAnimationFrame(this.raf);
    this.raf = 0;
  }
  private step = () => {
    this.raf = 0;
    if (!this.w) return;
    const still = motion() !== 'full',
      was = this.x;
    this.frame++;
    if (still && !this.drag) this.x = this.to;
    else if (this.drag) this.x += (this.to - this.x) * 0.5;
    else {
      this.v = (this.v + (this.to - this.x) * 0.13) * 0.74;
      this.x += this.v;
    }
    this.kick = still ? 0 : Math.max(this.kick * 0.9, Math.min(1, Math.abs(this.x - was) * 30));
    this.moving = false;
    this.g.clearRect(0, 0, this.w, this.h);
    this.g.fillStyle = getComputedStyle(this.canvas).color;
    const more = this.paint({
      g: this.g,
      w: this.w,
      h: this.h,
      x: this.x,
      drag: this.drag,
      kick: this.kick,
      frame: this.frame,
      still,
      ease: (i, to) => {
        const s = (this.heights[i] ??= { h: still ? to : 5, v: 0 });
        s.v = still ? 0 : (s.v + (to - s.h) * 0.2) * 0.68;
        s.h = still ? to : s.h + s.v;
        if (Math.abs(s.v) > 0.02) this.moving = true;
        return s.h;
      },
    });
    if (!this.bare) this.handle();
    if (
      more ||
      this.moving ||
      this.kick > 0.01 ||
      Math.abs(this.x - this.to) > 0.0004 ||
      Math.abs(this.v) > 0.0004
    )
      this.wake();
  };
  private handle() {
    const at = PAD + this.x * (this.w - 2 * PAD),
      tall = this.h * (this.drag ? 0.98 : 0.88);
    this.g.globalAlpha = 1;
    bar(this.g, Math.min(this.w - 6, Math.max(0, at - 3)), this.h / 2, 6, tall, 3);
  }
}
export function bar(
  g: CanvasRenderingContext2D,
  x: number,
  mid: number,
  w: number,
  h: number,
  r = 2,
) {
  g.beginPath();
  g.roundRect(x, mid - h / 2, w, h, r);
  g.fill();
}

const wave = (u: number) =>
  (0.16 + 0.84 * u ** 1.15) *
  (0.5 + 0.5 * Math.abs(Math.sin(u * 21 + 0.6) * 0.62 + Math.sin(u * 47 + 1.1) * 0.38));
/** The voice: it grows with the quality, and what this computer cannot do stays flat. */
export function voice(b: Bars, from: number, to: number, bare: boolean) {
  const n = Math.round(b.w / 9),
    gap = (b.w - 2 * PAD) / (n - 1),
    at = PAD + b.x * (b.w - 2 * PAD),
    alive = b.x > 0.985 && !b.still && !bare;
  for (let i = 0; i < n; i++) {
    const u = i / (n - 1),
      x = PAD + i * gap,
      d = (x - at) / 46,
      near = bare ? 0 : Math.exp(-d * d),
      no = u > to + 0.004 || u < from - 0.004,
      on = !bare && x <= at;
    let h = wave(u) * b.h * 0.74;
    if (no) h *= 0.5;
    else {
      if (!on) h *= 0.8;
      h += near * (b.drag ? 20 : 11) + b.kick * near * 16 * Math.sin(i * 1.7 + b.frame * 0.4);
      if (alive) h += Math.sin(b.frame * 0.06 + i * 0.42) * 4 * u;
    }
    h = b.ease(i, Math.max(5, Math.min(b.h - 4, h)));
    if (!bare && Math.abs(x - at) < 7) continue;
    b.g.globalAlpha = no ? 0.13 : on ? 1 : 0.36;
    bar(b.g, x - 2, b.h / 2, 4, h);
  }
  return alive;
}
/** One cell for every 0.1 GB: used, allowed but not needed, or left to other programs. */
export function cells(b: Bars, n: number, cap: number, peak: number) {
  const cw = Math.max(3, b.w / n - 5),
    gap = (b.w - cw) / (n - 1),
    at = PAD + b.x * (b.w - 2 * PAD);
  for (let i = 0; i < n; i++) {
    const x = cw / 2 + i * gap,
      d = (x - at) / 30,
      no = i > cap,
      on = x <= at + 1;
    const h = b.ease(i, (no ? 10 : 20) + (no ? 0 : Math.exp(-d * d) * (b.drag ? 12 : 6)));
    if (Math.abs(x - at) < gap * 0.6) continue;
    b.g.globalAlpha = on ? (i <= peak ? 1 : 0.36) : no ? 0.1 : 0.16;
    bar(b.g, x - cw / 2, b.h / 2, cw, h);
  }
  return false;
}
/** Past the end it gives a little, like a rubber band. */
export const pull = (v: number, end: number) =>
  v > end ? end + (1 - Math.exp(-(v - end) * 5)) * 0.05 : v;
