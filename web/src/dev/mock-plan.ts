import type {
  AppSettings,
  DownloadPlan,
  HardwareInfo,
  ModelInfo,
  ModelOptions,
  ModelPreset,
  ModelTier,
  PlanItem,
  PlanRequest,
  PresetStep,
  SpeedBasis,
} from '@/lib/api';

type Real = 'max' | 'standard';
const Q17 = 'qwen3-asr-1.7b',
  Q06 = 'qwen3-asr-0.6b';
/** Default models for the demo; the real list is decided by the server. */
const PICK: Record<Real, Record<string, string[]>> = {
  max: {
    separation: ['bs-roformer-leap-xe'],
    'separation.karaoke': ['bs-roformer-karaoke-anvuew'],
    'asr.zh': [Q17],
    'asr.ja': [Q17],
    'asr.ko': [Q17],
    'asr.yue': [Q17],
    'asr.nan': ['firered-asr2-aed'],
    'asr.en': ['cohere-transcribe-2'],
    lid: [Q17],
    'align.zh': ['mms-fa', 'w2v-bert-lyrics'],
    'align.ko': ['mms-fa', 'w2v-bert-lyrics'],
    'align.nan': ['mms-fa', 'w2v-bert-lyrics'],
    'align.yue': ['mms-fa', 'w2v-bert-lyrics'],
    'align.ja': ['mms-fa', 'w2v-bert-lyrics', 'wav2vec2-ja'],
    'align.en': ['w2v-bert-lyrics', 'hubert-en', 'mms-fa'],
    vad: ['firered-vad'],
    f0: ['rmvpe'],
    notes: ['game-1.0.3-large'],
    beats: ['beat-this'],
  },
  standard: {
    separation: ['mel-roformer-kim'],
    'separation.karaoke': ['bs-roformer-karaoke-anvuew'],
    'asr.zh': [Q06],
    'asr.ja': [Q06],
    'asr.ko': [Q06],
    'asr.yue': [Q06],
    'asr.nan': [Q06],
    'asr.en': ['cohere-transcribe-2-nano'],
    lid: [Q06],
    'align.zh': ['mms-fa'],
    'align.ko': ['mms-fa'],
    'align.nan': ['mms-fa'],
    'align.yue': ['mms-fa'],
    'align.ja': ['mms-fa'],
    'align.en': ['w2v-bert-lyrics'],
    vad: ['firered-vad'],
    f0: ['rmvpe'],
    notes: ['game-1.0.3-medium'],
    beats: ['beat-this'],
  },
};
export function mockPlan(
  models: ModelInfo[],
  extra: PlanItem[],
  saved: AppSettings['models'],
  best: ModelTier,
  r: PlanRequest,
): DownloadPlan {
  const wish = r.tier ?? saved.tier,
    tier = wish === 'auto' ? best : wish,
    languages = r.languages ?? saved.languages,
    over = r.overrides ?? saved.overrides,
    items: PlanItem[] = [],
    defaults: Record<string, string> = {};
  if (tier === 'max' || tier === 'standard')
    for (const [task, usual] of Object.entries(PICK[tier])) {
      const lang = languages.find((l) => task.endsWith(`.${l}`)),
        each = /^(asr|align)\./.test(task),
        ids = task === 'lid' && languages.includes('yue') ? ['firered-lid'] : usual;
      if (
        (each && !lang) ||
        (task === 'separation.karaoke' && !(r.split_backing ?? saved.split_backing))
      )
        continue;
      defaults[task] = ids[0];
      for (const id of [over[task] ?? ids[0], ...ids.slice(1)]) {
        const m = models.find((x) => x.id === id);
        if (!m) continue;
        let i = items.find((x) => x.id === id);
        if (!i)
          items.push(
            (i = {
              id,
              kind: 'model',
              name: m.name,
              tasks: [],
              languages: [],
              bytes: m.bytes,
              approximate: false,
              license: m.license,
              commercial_use: m.commercial_use,
              homepage: m.homepage,
              state: m.state,
              progress: m.progress,
            }),
          );
        if (!i.tasks.includes(task)) i.tasks.push(task);
        if (each && lang && !i.languages.includes(lang)) i.languages.push(lang);
      }
    }
  const python = tier === 'max' || tier === 'standard',
    have = extra.find((x) => x.id === 'python-env')?.state === 'ready';
  const unused = models
    .filter((m) => m.state === 'ready' && !items.some((i) => i.id === m.id))
    .map((m) => m.id);
  return structuredClone({
    tier,
    languages,
    items: [
      ...items,
      ...extra.filter((x) => (x.id === 'python-env' ? python : x.id !== 'uv' || (python && !have))),
    ],
    free_bytes: 230 * 1e9,
    unused,
    defaults,
  });
}
/** Processing options for the demo; the real conditions are judged by the server. */
export function mockOptions(
  models: ModelInfo[],
  saved: AppSettings['models'],
  hw: HardwareInfo,
  speed: SpeedBasis,
): ModelOptions {
  const gpu = !!hw.gpus.length,
    tier = saved.tier === 'auto' ? hw.recommended_tier : saved.tier,
    all = (s: AppSettings['models']) => mockPlan(models, [], s, tier, {}).items,
    size = (s: AppSettings['models']) => all(s).reduce((n, i) => n + i.bytes, 0),
    vram = (s: AppSettings['models']) =>
      Math.max(0, ...all(s).map((i) => models.find((m) => m.id === i.id)?.vram_mb ?? 0));
  const card = hw.gpus[0]?.vram_total_mb ?? 0,
    usable = card - 1068;
  const step = (id: PresetStep['id'], level: number, ...runs: [number, number][]): PresetStep => ({
    id,
    level,
    runs: runs.map(([vram_mb, seconds]) => ({ vram_mb, seconds })),
  });
  const steps = (id: ModelPreset['id'], short: boolean): PresetStep[] => {
    const heavy = id === 'fine' || id === 'best',
      kim = id === 'fastest' || id === 'faster';
    if (!gpu)
      return [
        step('separation', kim ? (id === 'faster' ? 1 : 0) : 2, [0, id === 'faster' ? 420 : 230]),
        step('backing', 0, [0, 300]),
        step('lyrics', 0, [0, 60]),
        step('timing', 0, [0, 30]),
        step('pitch', 0, [0, 5]),
        step('other', 0, [0, 9.8]),
      ];
    return [
      step('separation', kim ? 0 : short ? 1 : 2, [0, kim ? 11.3 : short ? 22.9 : 29.3]),
      step('backing', short ? 0 : 1, [0, short ? 12.8 : 14.7]),
      heavy
        ? step('lyrics', 1, [5600, 27.7], [5100, 29.2], [0, 32])
        : step('lyrics', 0, [3200, 20.1], [2700, 21.7], [2250, 22.9], [0, 24.6]),
      step('timing', id === 'fastest' ? 0 : 1, [0, id === 'fastest' ? 7.2 : 7.7]),
      step('pitch', id === 'fastest' ? 0 : 1, [0, id === 'fastest' ? 11.6 : 16]),
      step('other', 0, [0, 9.8]),
    ];
  };
  const small = Object.fromEntries(
    Object.entries(PICK.standard)
      .filter(([k]) => k.startsWith('asr.'))
      .map(([k, v]) => [k, v[0]]),
  );
  const best = !gpu ? 'fastest' : card >= 9800 ? 'best' : 'balanced';
  const of = (
    id: ModelPreset['id'],
    t: ModelTier,
    overrides: Record<string, string>,
    short_pieces: boolean,
    need: number,
  ): ModelPreset => {
    const s = { ...saved, tier: t, overrides, split_backing: true };
    return {
      id,
      tier: t,
      overrides,
      split_backing: true,
      short_pieces,
      bytes: t === 'light' ? 1.3e9 : size(s),
      need_mb: gpu ? need : 0,
      steps: steps(id, short_pieces || id === 'fastest'),
      blocked:
        !gpu && t !== 'light'
          ? { type: 'no_gpu' }
          : gpu && need > usable
            ? { type: 'vram', need_mb: need + 1068, have_mb: card }
            : null,
      recommended: id === best,
    };
  };
  const presets = [
    of('fastest', gpu ? 'standard' : 'light', {}, false, 2100),
    of(
      'faster',
      gpu ? 'max' : 'light',
      gpu
        ? { ...small, separation: 'mel-roformer-kim' }
        : { separation: 'melband-roformer-kim-onnx' },
      gpu,
      2200,
    ),
    of('balanced', 'max', small, true, 2200),
    of('fine', 'max', {}, true, 4800),
    of('best', 'max', {}, false, 4800),
  ];
  const same = (p: ModelPreset) =>
    p.tier === tier &&
    p.split_backing === saved.split_backing &&
    p.short_pieces === saved.short_pieces &&
    JSON.stringify(p.overrides) === JSON.stringify(saved.overrides);
  const choices = Object.fromEntries(
    Object.keys(mockPlan(models, [], saved, tier, {}).defaults)
      .map(
        (k) =>
          [
            k,
            models
              .filter((m) => m.tasks.includes(k))
              .map((m) => ({
                id: m.id,
                name: m.name,
                bytes: m.bytes,
                vram_mb: m.vram_mb,
                blocked:
                  m.id === 'firered-asr2-aed'
                    ? { type: 'vram' as const, need_mb: 16700, have_mb: 12282 }
                    : null,
              })),
          ] as const,
      )
      .filter((x) => x[1].length > 1),
  );
  return structuredClone({
    presets,
    current: presets.find(same)?.id ?? null,
    choices,
    bytes: size(saved),
    vram_mb: vram(saved),
    blocked: null,
    vram_usable_mb: gpu ? usable : null,
    vram_most_mb: 5632,
    speed,
  });
}
export const mockExtra = (setup: boolean): PlanItem[] =>
  (
    [
      ['yt-dlp', 'yt-dlp', 24, 'GPL-3.0+'],
      ['ffmpeg', 'FFmpeg', 83, 'LGPL-2.1+'],
      ['js-runtime', 'Deno', 44, 'MIT'],
      ['uv', 'uv', 16, 'Apache-2.0 / MIT'],
      ['python-env', 'Python、PyTorch（CUDA）', 2320, 'PSF-2.0 / BSD-3-Clause'],
    ] as const
  ).map(([id, name, mb, license]) => ({
    id,
    kind: id === 'python-env' ? 'runtime' : 'tool',
    name,
    tasks: [],
    languages: [],
    bytes: mb * 1e6,
    approximate: true,
    license,
    commercial_use: true,
    homepage: 'https://github.com',
    state: setup ? 'missing' : 'ready',
    progress: 0,
  }));
