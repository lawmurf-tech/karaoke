import { expect, test } from 'vitest';
import type { AppSettings, HardwareInfo, ModelPreset } from '@/lib/api';
import { blockText, patchOf, picks } from './options';
import { apply } from './patch';

const hw = (mb?: number, tier = 'max') =>
  ({
    recommended_tier: tier,
    gpus: mb ? [{ name: 'g', vram_total_mb: mb, vram_free_mb: mb, cuda: true }] : [],
  }) as unknown as HardwareInfo;
const preset = (x: Partial<ModelPreset>): ModelPreset => ({
  id: 'fastest',
  tier: 'standard',
  overrides: {},
  split_backing: true,
  bytes: 0,
  short_pieces: false,
  need_mb: 0,
  steps: [],
  blocked: null,
  recommended: false,
  ...x,
});

test('選預設會清掉原本個別指定的模型', () => {
  const now = { 'asr.ja': 'x', separation: 'y' },
    p = picks(preset({ overrides: { separation: 'fast' }, split_backing: false }), hw(12282));
  const s = apply(
    { models: { overrides: now, tier: 'max', split_backing: true } } as unknown as AppSettings,
    { models: patchOf(p, now) },
  );
  expect(s.models).toEqual({
    tier: 'standard',
    split_backing: false,
    short_pieces: false,
    overrides: { separation: 'fast' },
  });
});
test('建議的預設存成自動', () => {
  expect(picks(preset({ id: 'best', tier: 'max', recommended: true }), hw(12282)).tier).toBe(
    'auto',
  );
  expect(picks(preset({ id: 'balanced', tier: 'standard' }), hw(6144, 'standard')).tier).toBe(
    'standard',
  );
});
test('原因寫出需要多少、這台有多少', () => {
  expect(blockText({ type: 'vram', need_mb: 6200, have_mb: 4096 })).toBe(
    '需要 6.1 GB 顯示卡記憶體，這台有 4.0 GB',
  );
  expect(blockText({ type: 'no_gpu' })).toContain('CUDA');
  expect(blockText({ type: 'no_gpu' })).toContain('Mac');
});
