import { expect, test } from 'vitest';
import type { ModelOptions, ModelPreset, PresetStep } from '@/lib/api';
import {
  clock,
  details,
  fromLimit,
  lack,
  memory,
  peak,
  range,
  reach,
  reason,
  toLimit,
  total,
} from './quality';

const step = (id: PresetStep['id'], ...runs: [number, number][]): PresetStep => ({
  id,
  level: 1,
  runs: runs.map(([vram_mb, seconds]) => ({ vram_mb, seconds })),
});
const preset = (id: ModelPreset['id'], need_mb: number, x: Partial<ModelPreset> = {}) =>
  ({
    id,
    tier: 'max',
    need_mb,
    steps: [step('lyrics', [5600, 10], [5100, 12], [0, 20]), step('other', [0, 5])],
    blocked: null,
    ...x,
  }) as ModelPreset;
const all = [preset('fastest', 2100), preset('balanced', 2200), preset('best', 4800)];
const options = (vram_usable_mb: number | null) =>
  ({ vram_usable_mb, vram_most_mb: 5632, presets: all }) as ModelOptions;

test('how far the memory slider goes', () => {
  expect(memory(options(null))).toBeNull();
  expect(memory(options(11214))).toEqual({ end: 5.5, cap: 5.5 });
  expect(memory(options(5070))).toEqual({ end: 5.5, cap: 4.9 });
  expect(memory(options(2000))).toEqual({ end: 5.5, cap: 2.5 });
});
test('at its end the slider saves no limit', () => {
  expect(toLimit(4.9, 4.9)).toBeNull();
  expect(toLimit(4.7, 4.9)).toBe(4813);
  expect(fromLimit(4813, 4.9)).toBe(4.7);
  expect(fromLimit(null, 4.9)).toBe(4.9);
  expect(fromLimit(9000, 4.9)).toBe(4.9);
  // The number that the page asks for is enough for the server.
  expect(toLimit(4.7, 5.5)).toBeGreaterThanOrEqual(all[2].need_mb);
});
test('the presets within the memory', () => {
  expect(reach(all, null)).toEqual([0, 2]);
  expect(reach(all, 4.7)).toEqual([0, 2]);
  expect(reach(all, 4.6)).toEqual([0, 1]);
  expect(reach([all[0], preset('fine', 0, { blocked: { type: 'no_gpu' } })], null)).toEqual([0, 0]);
  const ram = preset('fastest', 0, { blocked: { type: 'ram', need_mb: 8500, have_mb: 8192 } });
  expect(reach([ram, all[1]], null)).toEqual([1, 1]);
  expect(reach([ram], null)).toEqual([-1, -1]);
  expect(lack(ram)).toBe('要 9 GB 記憶體');
});
test('less memory takes longer', () => {
  expect([5.5, 5.0, 4.7].map((gb) => total(all[2], gb))).toEqual([15, 17, 25]);
  expect(peak(all[2], 5.5)).toBe(5.5);
  expect(peak(all[2], 4.7)).toBe(4.7);
  expect(details(all[2], 5.5)[0].how).toBe('最準');
  expect(details(all[2], 4.7)[0].how).toBe('最準，分小批執行');
  expect(details(all[2], 4.7)).toHaveLength(1);
});
test('times', () => {
  const text = (c: { n: string; unit: string }[]) => c.map((x) => x.n + x.unit.trim()).join('');
  expect(text(clock(105))).toBe('1分45秒');
  expect(text(clock(65))).toBe('1分05秒');
  expect(text(clock(60))).toBe('1分');
  expect(text(clock(45))).toBe('45秒');
  expect(text(clock(640))).toBe('11分');
  expect(text(range(110))).toBe('1–3分');
});
test('why the slider stops', () => {
  const vram = preset('best', 4800, { blocked: { type: 'vram', need_mb: 5868, have_mb: 4096 } });
  expect(lack(vram)).toBe('要 4.7 GB');
  expect(reason(vram, options(3028))).toBe('這張顯示卡最多能用 2.9 GB，「最佳」要 4.7 GB。');
  expect(reason(all[2], options(11214))).toBe('把下面的記憶體調到 4.7 GB 就能用。');
  expect(reason(preset('best', 0, { blocked: { type: 'no_gpu' } }), options(null))).toContain(
    'CUDA',
  );
});
