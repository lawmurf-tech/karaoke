<script lang="ts">
  import { motion } from '@/lib/ui/motion';
  import { drawScene, pulse, sceneWidth, type Scene } from '../render/scenes';
  /** An animated background that fills its parent. Without motion it is a still picture. */
  let {
    scene,
    level = 0,
    beats = [],
    position = () => null,
  }: {
    scene: Scene;
    /** Effect reduction level: fewer pictures per second from 1, a still picture from 3 */
    level?: number;
    beats?: readonly number[];
    /** Milliseconds into the song while it plays */
    position?: () => number | null;
  } = $props();
  let canvas = $state<HTMLCanvasElement>();
  $effect(() => {
    const c = canvas,
      g = c?.getContext('2d', { alpha: false });
    if (!c || !g) return;
    const still = level >= 3,
      gap = 1000 / (level ? 15 : 30),
      id = scene;
    let last = -Infinity,
      raf = 0;
    const paint = (at: number) => {
      const at_ms = motion() === 'full' ? position() : null;
      drawScene(id, g, c.width, c.height, 20 + at / 1000, at_ms === null ? 0 : pulse(beats, at_ms));
    };
    const size = () => {
      const { clientWidth: w, clientHeight: h } = c;
      if (!w || !h) return;
      c.width = sceneWidth(id, w * Math.min(2, devicePixelRatio || 1));
      c.height = Math.max(1, Math.round((c.width * h) / w));
      paint(still || motion() === 'off' ? 0 : performance.now());
    };
    const watch = new ResizeObserver(size);
    watch.observe(c);
    size();
    const frame = (at: number) => {
      raf = requestAnimationFrame(frame);
      // A little early is fine; otherwise a 60 Hz screen would show only every third picture.
      if (at - last < gap - 4 || motion() === 'off') return;
      last = at;
      paint(at);
    };
    if (!still) raf = requestAnimationFrame(frame);
    return () => {
      cancelAnimationFrame(raf);
      watch.disconnect();
    };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
</style>
