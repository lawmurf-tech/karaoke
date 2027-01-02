import { afterEach, beforeEach, expect, test, vi } from 'vitest';

/** A page on plain HTTP: no audio thread, and a clock that the test moves. */
class Plain {
  sampleRate = 48000;
  currentTime = 0;
  state = 'running';
  destination = {};
  played: { at: number; data: Float32Array[] }[] = [];
  createGain = () => ({ connect() {}, disconnect() {} });
  createBuffer = (n: number, len: number) => {
    const data = Array.from({ length: n }, () => new Float32Array(len));
    return { data, getChannelData: (i: number) => data[i] };
  };
  createBufferSource = () => {
    const s = {
      buffer: null as unknown as { data: Float32Array[] },
      connect() {},
      start: (t: number) =>
        this.played.push({ at: Math.round(t * this.sampleRate), data: s.buffer.data }),
    };
    return s;
  };
}
const tick = async (c: Plain, ms: number) => {
  for (let t = 0; t < ms; t += 20) {
    c.currentTime += 0.02;
    await new Promise((r) => setTimeout(r, 0));
    vi.advanceTimersByTime(20);
  }
};
/** Every sample differs from the next, so that a lost or repeated piece shows. */
const ramp = (from: number, n: number) =>
  Int16Array.from({ length: n * 2 }, (_, i) => ((from + (i >> 1)) % 30000) + 1);
beforeEach(() => void vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] }));
afterEach(() => void vi.useRealTimers());

test('plays without an audio thread: no gaps, exact times, pause and seek', async () => {
  const { loadProcessors, processorNode } = await import('./inline'),
    c = new Plain(),
    ctx = c as unknown as AudioContext;
  await loadProcessors(ctx, 'unused.js');
  const n = processorNode(ctx, 'kara-player', {
      numberOfInputs: 0,
      numberOfOutputs: 1,
      outputChannelCount: [2],
    }),
    marks: { at: number; pos: number; rate: number }[] = [],
    CHUNK = 65536;
  let stretch = false;
  n.port.onmessage = (e: MessageEvent) => {
    if (e.data.t === 'mark') marks.push(e.data.mark);
    if (e.data.t === 'ready') stretch = true;
  };
  n.port.postMessage({ t: 'open', stems: 1, frames: CHUNK * 3 });
  for (let i = 0; i < 3; i++)
    n.port.postMessage({
      t: 'pcm',
      stem: 0,
      index: i,
      data: ramp(i * CHUNK, CHUNK),
      upto: (i + 1) * CHUNK,
    });
  n.port.postMessage({ t: 'end', stem: 0, frames: CHUNK * 3 });
  n.port.postMessage({ t: 'gain', g: [1, 0, 0] });
  n.port.postMessage({ t: 'play' });
  await tick(c, 2000);

  // Every piece starts where the last one ended.
  for (let i = 1; i < c.played.length; i++) expect(c.played[i].at - c.played[i - 1].at).toBe(1024);
  // What is heard at a time is the sample that the mark promises for that time.
  const go = marks.find((m) => m.rate === 1)!,
    at = (frame: number) => {
      const p = c.played.find((x) => x.at <= frame && frame < x.at + 1024)!;
      return Math.round(p.data[0][frame - p.at] * 32768);
    },
    start = Math.round(go.at * 48000);
  for (const d of [30_000, 65_535, 65_536, 80_001]) expect(at(start + d)).toBe((d % 30000) + 1);

  // Key changes need the WebAssembly part, which starts on the page as well.
  expect(stretch).toBe(true);
  n.port.postMessage({ t: 'tune', rate: 1, key: 3 });
  await tick(c, 600);
  expect(Math.max(...c.played.at(-1)!.data[0])).toBeGreaterThan(0.05);

  n.port.postMessage({ t: 'pause' });
  await tick(c, 400);
  expect(c.played.at(-1)!.data[0].every((x) => x === 0)).toBe(true);
  n.port.postMessage({ t: 'seek', pos: 1000 });
  await tick(c, 100);
  expect(marks.at(-1)).toMatchObject({ pos: 1000, rate: 0 });
  c.state = 'closed';
  const before = c.played.length;
  await tick(c, 200);
  expect(c.played.length).toBe(before);
  n.port.close();
});
