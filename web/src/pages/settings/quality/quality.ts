import type { ModelOptions, ModelPreset, PresetId, PresetStep, SpeedBasis } from '@/lib/api';
import { t, type Key } from '@/lib/i18n';
import { blockText } from '../options';

/** The least that the memory slider offers, in GB. The light models fit into it. */
export const LEAST = 2.5;
/** Steps of the memory slider. */
export const STEP = 0.1;
const round = (gb: number) => Math.round(gb * 10) / 10;

/** The memory slider: its end, and how far it goes on this card. Null when there is nothing to
 * limit: without a card, and on a Mac, where the memory belongs to everything. */
export function memory(o: ModelOptions) {
  if (o.vram_usable_mb == null) return null;
  const end = Math.max(LEAST + STEP, round(o.vram_most_mb / 1024));
  return {
    end,
    cap: Math.max(LEAST, Math.min(end, Math.floor((o.vram_usable_mb / 1024) * 10 + 0.001) / 10)),
  };
}
/** Settings hold MB, and nothing when the slider is at its end. */
export const toLimit = (gb: number, cap: number) =>
  gb >= cap - STEP / 2 ? null : Math.round(gb * 1024);
export const fromLimit = (mb: number | null | undefined, cap: number) =>
  mb == null ? cap : Math.max(LEAST, Math.min(cap, round(mb / 1024)));

/** What a preset needs, rounded up so that the slider at this number is enough. */
export const need = (p: ModelPreset) => Math.ceil((p.need_mb / 1024) * 10 - 0.001) / 10;
/**
 * The first and the last preset that run with `gb` of graphics memory; -1 when none does. The first
 * is not always 0: on the processor the fastest model needs more memory than the next.
 */
export function reach(presets: ModelPreset[], gb: number | null): [low: number, top: number] {
  const runs = (p: ModelPreset) => !p.blocked && (gb == null || need(p) <= gb + STEP / 2);
  return [presets.findIndex(runs), presets.findLastIndex(runs)];
}

const run = (s: PresetStep, gb: number | null) =>
  s.runs.find((r) => gb == null || r.vram_mb <= gb * 1024 + 50) ?? s.runs.at(-1)!;
export const seconds = (s: PresetStep, gb: number | null) => run(s, gb).seconds;
export const total = (p: ModelPreset, gb: number | null) =>
  p.steps.reduce((n, s) => n + seconds(s, gb), 0);
/** GB that the largest step takes. */
export const peak = (p: ModelPreset, gb: number | null) =>
  Math.max(need(p), ...p.steps.map((s) => round(run(s, gb).vram_mb / 1024)));

/** Numbers and units, so that the units can be drawn smaller. */
export type Clock = { n: string; unit: string }[];
export function clock(s: number): Clock {
  const all = s >= 570 ? Math.round(s / 60) * 60 : s,
    m = Math.floor(all / 60),
    rest = Math.round(all % 60);
  const min = { n: String(m), unit: t('settings.quality.min') },
    sec = { n: String(rest).padStart(m ? 2 : 1, '0'), unit: t('settings.quality.sec') };
  return m && rest ? [min, sec] : m ? [min] : [sec];
}
/** A guess is only good for whole minutes. */
export function range(s: number): Clock {
  const from = Math.max(1, Math.floor((s * 0.8) / 60)),
    to = Math.max(from + 1, Math.ceil((s * 1.35) / 60));
  return [{ n: `${from}–${to}`, unit: t('settings.quality.min') }];
}
/** `ready`: the models are here, so the test that follows the download is over or never comes. */
export const basisText = (b: SpeedBasis, ready: boolean) =>
  t(
    `settings.quality.by.${b}${ready && (b === 'guess' || b === 'unknown') ? '_ready' : ''}` as Key,
  );

export const name = (id: PresetId) => t(`settings.quality.${id}.l`);
export const what = (p: ModelPreset) =>
  t(
    p.tier === 'light'
      ? p.id === 'fastest'
        ? 'settings.quality.cpu_fastest'
        : 'settings.quality.cpu_faster'
      : `settings.quality.${p.id}.h`,
  );

/** The short line below the name of a preset that cannot be chosen. */
export function lack(p: ModelPreset) {
  const b = p.blocked;
  if (!b || b.type === 'vram') return t('settings.quality.need', { n: need(p).toFixed(1) });
  return b.type === 'ram'
    ? t('settings.quality.need_ram', { n: Math.ceil(b.need_mb / 1024) })
    : b.type === 'no_gpu' || b.type === 'old_gpu'
      ? t('settings.quality.need_gpu')
      : '';
}
/** Why the slider stops before `p`. */
export function reason(p: ModelPreset, o: ModelOptions) {
  const m = memory(o),
    n = need(p).toFixed(1);
  if (p.blocked?.type === 'vram' && m)
    return t('settings.quality.card', { have: m.cap.toFixed(1), name: name(p.id), need: n });
  if (p.blocked) return `${t('settings.quality.not', { name: name(p.id) })}${blockText(p.blocked)}`;
  return t('settings.quality.raise', { need: n });
}

export type Detail = {
  id: PresetStep['id'];
  name: string;
  how: string;
  better: boolean;
  s: number;
};
/** One line for every step that has a choice. */
export const details = (p: ModelPreset, gb: number | null): Detail[] =>
  p.steps
    .filter((s) => s.id !== 'other')
    .map((s) => ({
      id: s.id,
      name: t(`settings.quality.step.${s.id}` as Key),
      how:
        t(`settings.quality.level.${s.id}_${s.level}` as Key) +
        (s.id === 'lyrics' && p.tier !== 'light' && run(s, gb) !== s.runs[0]
          ? t('settings.quality.batches')
          : ''),
      better: s.level > 0,
      s: seconds(s, gb),
    }));
