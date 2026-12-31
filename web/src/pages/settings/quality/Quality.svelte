<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { Tween } from 'svelte/motion';
  import type { ModelOptions, ModelPreset, PresetId } from '@/lib/api';
  import { t } from '@/lib/i18n';
  import { motion } from '@/lib/ui/motion';
  import { BarSlider, cells, PAD, pull, voice } from './bars';
  import * as q from './quality';

  /**
   * Speed against quality, and below it how much memory of the graphics card may be used. All
   * presets are always there: those that do not fit are dimmed and hold the slider back.
   */
  let {
    options,
    value,
    limit,
    compact = false,
    ready = false,
    onchange,
  }: {
    options: ModelOptions;
    /** Null for settings that are none of the presets. */
    value: PresetId | null;
    /** MB, null without a limit. */
    limit: number | null;
    compact?: boolean;
    /** The models of `value` are downloaded. */
    ready?: boolean;
    /** The sliders came to rest. */
    onchange: (id: PresetId | null, limit: number | null) => void;
  } = $props();

  const list = $derived(options.presets),
    last = $derived(list.length - 1),
    mem = $derived(q.memory(options));
  const indexOf = (id: PresetId | null) => list.findIndex((p) => p.id === id);
  /** What the user asked for. It comes back when there is enough memory for it again. */
  let want = $state(untrack(() => indexOf(value))),
    gb = $state(untrack(() => (mem ? q.fromLimit(limit, mem.cap) : 0))),
    bump = $state<ModelPreset | null>(null),
    hold = $state<'a' | 'b' | null>(null);
  const ends = $derived(q.reach(list, mem && gb)),
    low = $derived(ends[0]),
    top = $derived(ends[1]),
    cur = $derived(want < 0 ? want : Math.max(low, Math.min(want, top))),
    now = $derived(cur < 0 ? null : list[cur]),
    use = $derived(mem && gb),
    seconds = $derived(now ? Math.round(q.total(now, use) / 5) * 5 : 0),
    used = $derived(now ? q.peak(now, use) : 0),
    rows = $derived(now && !compact ? q.details(now, use) : []);
  $effect(() => {
    const i = indexOf(value),
      m = mem && q.fromLimit(limit, mem.cap);
    untrack(() => {
      if (hold || timer) return;
      if (i !== cur) want = i;
      if (m != null && m !== gb) gb = m;
    });
  });

  const shown = new Tween(
    untrack(() => seconds),
    { easing: cubicOut },
  );
  $effect(() => {
    shown.set(seconds, { duration: motion() === 'full' ? 350 : 0 });
  });
  const time = $derived(
    options.speed === 'guess' ? q.range(seconds) : q.clock(Math.round(shown.current)),
  );

  let timer = $state.raw<ReturnType<typeof setTimeout>>();
  function settle(wait = 0) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      const max = mem && q.toLimit(gb, mem.cap),
        id = now?.id ?? null;
      if (id !== value || max !== limit) onchange(id, max);
    }, wait);
  }
  function quality(i: number, over = 0) {
    if (top < 0) return;
    const next = Math.max(low, Math.min(top, i));
    if (next !== cur && hold) navigator.vibrate?.(8);
    want = next;
    bump = over ? (list[over < 0 ? low - 1 : top + 1] ?? null) : null;
  }
  function amount(x: number) {
    if (!mem) return;
    gb = Math.round(Math.max(q.LEAST, Math.min(mem.cap, x)) * 10) / 10;
    bump = null;
  }

  let ca = $state<HTMLCanvasElement>(),
    cb = $state<HTMLCanvasElement>(),
    a = $state.raw<BarSlider>(),
    b = $state.raw<BarSlider>();
  const n = $derived(mem ? Math.round((mem.end - q.LEAST) / q.STEP) + 1 : 0),
    cellOf = (x: number) => Math.round((x - q.LEAST) / q.STEP),
    atB = $derived(mem ? (gb - q.LEAST) / (mem.end - q.LEAST) : 0);
  onMount(() => {
    const s = new BarSlider(
      ca!,
      (x) => voice(x, low / last, top / last, cur < 0),
      Math.max(0, cur) / last,
    );
    a = s;
    const o = new ResizeObserver(() => {
      s.size();
      b?.size();
    });
    o.observe(ca!);
    return () => {
      o.disconnect();
      s.stop();
      clearTimeout(timer);
    };
  });
  $effect(() => {
    if (!cb) return;
    const s = untrack(
      () => new BarSlider(cb!, (x) => cells(x, n, cellOf(mem!.cap), cellOf(used)), atB),
    );
    b = s;
    s.size();
    return () => {
      s.stop();
      b = undefined;
    };
  });
  $effect(() => {
    if (!a) return;
    void ends;
    a.bare = cur < 0;
    if (hold === 'a') a.wake();
    else a.go(Math.max(0, cur) / last);
  });
  $effect(() => {
    if (!b) return;
    void used;
    if (hold === 'b') b.wake();
    else b.go(atB);
  });

  /** Dragging. `move` gets the place of the pointer, 0 to 1. */
  function grip(id: 'a' | 'b', move: (v: number) => void) {
    const bars = () => (id === 'a' ? a : b);
    const at = (e: PointerEvent) => {
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      return Math.max(0, Math.min(1, (e.clientX - r.left - PAD) / (r.width - 2 * PAD)));
    };
    const end = () => {
      if (hold !== id) return;
      bars()!.drag = false;
      hold = null;
      settle();
    };
    return {
      onpointerdown(e: PointerEvent) {
        if (e.button) return;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        hold = id;
        bars()!.drag = true;
        move(at(e));
      },
      onpointermove(e: PointerEvent) {
        if (hold === id) move(at(e));
      },
      onpointerup: end,
      onpointercancel: end,
    };
  }
  const onA = grip('a', (v) => {
      const start = Math.max(0, low) / last,
        end = Math.max(0, top) / last;
      a!.go(v < start ? start - (pull(2 * start - v, start) - start) : pull(v, end));
      quality(Math.round(v * last), v > end + 0.05 ? 1 : v < start - 0.05 ? -1 : 0);
    }),
    onB = grip('b', (v) => {
      const span = mem!.end - q.LEAST,
        end = (mem!.cap - q.LEAST) / span;
      b!.go(pull(v, end));
      amount(q.LEAST + Math.min(v, end) * span);
    });
  const keys = (f: (d: number) => void) => (e: KeyboardEvent) => {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, Home: -99, End: 99 }[
      e.key
    ];
    if (!d) return;
    e.preventDefault();
    e.stopPropagation();
    f(d);
    settle(500);
  };
</script>

<div class={['q', { compact }]}>
  <div class="now">
    {#if now}
      {#if options.speed === 'unknown'}<p class="time word">{q.name(now.id)}</p>
      {:else}<p class="time num">
          {#each time as x (x.unit)}{x.n}<small>{x.unit}</small>{/each}
        </p>{/if}
      <p class="what">{q.what(now)}</p>
    {:else}<p class="time word">{t('settings.models.custom.l')}</p>
      <p class="what">{t('settings.models.custom.h')}</p>{/if}
  </div>
  {#if now}<p class="est">{q.basisText(options.speed, ready)}</p>{/if}

  <div
    class={['sl', 'a', { drag: hold === 'a' }]}
    role="slider"
    tabindex="0"
    aria-label={t('settings.quality.a')}
    aria-valuemin={1}
    aria-valuemax={list.length}
    aria-valuenow={cur + 1}
    aria-valuetext={now
      ? `${q.name(now.id)}${t('common.sep.comma')}${q.what(now)}`
      : t('settings.models.custom.l')}
    onkeydown={keys((d) =>
      quality(cur + d, Math.abs(d) > 1 ? 0 : cur + d > top ? 1 : cur + d < low ? -1 : 0),
    )}
    {...onA}
  >
    <canvas bind:this={ca}></canvas>
  </div>
  <div class="names">
    {#each list as p, i (p.id)}<button
        class={{ on: i === cur, in: i < cur, no: i > top || i < low }}
        style:left="calc({PAD}px + (100% - {2 * PAD}px) * {i / last})"
        tabindex="-1"
        onclick={() => {
          quality(i, i > top ? 1 : i < low ? -1 : 0);
          settle();
        }}
      >
        {q.name(p.id)}{#if i > top || i < low}<small>{q.lack(p)}</small>
        {:else if p.recommended}<small>{t('settings.models.recommended')}</small>{/if}
      </button>{/each}
  </div>
  <p class={['why', { on: !!bump }]} role="status">
    {bump ? q.reason(bump, options) : ''}
  </p>

  {#if mem}
    <div class="mem">
      <b>{t('settings.quality.b')}</b><span class="num">{gb.toFixed(1)} GB</span>
    </div>
    <div
      class={['sl', 'b', { drag: hold === 'b' }]}
      role="slider"
      tabindex="0"
      aria-label={t('settings.quality.b')}
      aria-valuemin={q.LEAST}
      aria-valuemax={mem.cap}
      aria-valuenow={gb}
      aria-valuetext="{gb.toFixed(1)} GB"
      onkeydown={keys((d) => amount(gb + d * q.STEP))}
      {...onB}
    >
      <canvas bind:this={cb}></canvas>
    </div>
    <p class="key num">
      {#if now}<span>
          <i></i>{t('settings.quality.used', { n: Math.min(used, gb).toFixed(1) })}
        </span>{/if}{#if now && gb - used > 0.15}<span>
          <i class="k2"></i>{t('settings.quality.spare')}
        </span>{/if}{#if gb < mem.end - 0.05}<span>
          <i class="k3"></i>{gb > mem.cap - 0.05
            ? t('settings.quality.absent')
            : t('settings.quality.others')}
        </span>{/if}
    </p>
  {/if}
  {#if rows.length}<dl>
      {#each rows as r (r.id)}<div>
          <dt>{r.name}</dt>
          <dd class={{ up: r.better }}>{r.how}</dd>
          <dd class="s num">
            {options.speed === 'unknown'
              ? ''
              : r.s < 100
                ? t('settings.quality.about', { n: Math.max(1, Math.round(r.s)) })
                : t('settings.quality.about_min', { n: Math.round(r.s / 60) })}
          </dd>
        </div>{/each}
    </dl>{/if}
</div>

<style>
  .q {
    color: var(--ink);
  }
  .now {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 20px;
  }
  .time {
    font-weight: 800;
    font-size: calc(56px * var(--scale));
    line-height: 1;
    letter-spacing: -0.02em;
    white-space: nowrap;
  }
  .word {
    font-size: calc(44px * var(--scale));
    letter-spacing: 0;
  }
  .time small {
    font-size: calc(21px * var(--scale));
    font-weight: 700;
    letter-spacing: 0;
    margin: 0 10px 0 5px;
  }
  .time small:last-child {
    margin-right: 0;
  }
  .what {
    text-align: right;
    text-wrap: balance;
    font-weight: 700;
    line-height: 1.4;
  }
  .est {
    color: var(--ink-2);
    font-size: var(--t-xs);
    margin-top: 12px;
  }
  .sl {
    cursor: grab;
    touch-action: pan-y;
    user-select: none;
    -webkit-user-select: none;
  }
  .drag {
    cursor: grabbing;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    color: var(--ink);
  }
  .a {
    height: calc(128px * var(--scale));
    margin-top: 18px;
  }
  .compact .a {
    height: calc(104px * var(--scale));
  }
  .b {
    height: calc(50px * var(--scale));
    margin-top: 8px;
  }
  .sl:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: 6px;
    border-radius: 8px;
  }
  .names {
    position: relative;
    height: calc(50px * var(--scale));
    margin-top: 6px;
  }
  .names button {
    position: absolute;
    top: 0;
    translate: -50% 0;
    padding: 4px 6px;
    font-weight: 700;
    font-size: var(--t-xs);
    line-height: 1.35;
    color: var(--ink-3);
    white-space: nowrap;
    transition: color 0.2s;
  }
  .names .in {
    color: var(--ink-2);
  }
  .names .on {
    color: var(--ink);
  }
  .names .no {
    opacity: 0.8;
  }
  .names button:first-child {
    left: 0 !important;
    translate: -6px 0;
    text-align: left;
  }
  .names button:last-child {
    left: auto !important;
    right: 0;
    translate: 6px 0;
    text-align: right;
  }
  .names small {
    display: block;
    font-size: 0.88em;
    font-weight: 500;
  }
  .why {
    min-height: 1.6em;
    font-size: var(--t-xs);
    color: var(--warn);
    opacity: 0;
    transition: opacity 0.2s;
  }
  .why.on {
    opacity: 1;
  }
  .mem {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 16px;
    margin-top: 14px;
  }
  .mem span {
    font-size: 1.3em;
    font-weight: 800;
    white-space: nowrap;
  }
  .key {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 20px;
    min-height: 1.6em;
    font-size: var(--t-xs);
    color: var(--ink-2);
    margin-top: 8px;
  }
  .key i {
    display: inline-block;
    width: 5px;
    height: 12px;
    border-radius: 2px;
    margin-right: 7px;
    vertical-align: -1px;
    background: var(--ink);
  }
  .key .k2 {
    opacity: 0.36;
  }
  .key .k3 {
    opacity: 0.14;
  }
  dl {
    margin-top: 24px;
    border-top: 1px solid var(--line);
  }
  dl div {
    display: grid;
    grid-template-columns: 8em minmax(0, 1fr) auto;
    gap: 12px;
    align-items: baseline;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }
  dt {
    font-weight: 700;
  }
  dd {
    color: var(--ink-3);
    font-size: var(--t-xs);
  }
  .up,
  .s {
    color: var(--ink);
  }
  @media (max-width: 519px) {
    .time {
      font-size: calc(44px * var(--scale));
    }
    .word {
      font-size: calc(34px * var(--scale));
    }
    .time small {
      font-size: calc(17px * var(--scale));
      margin-right: 6px;
    }
    .a {
      height: calc(108px * var(--scale));
    }
    .names button {
      padding: 4px 2px;
    }
    .names button:first-child {
      translate: -2px 0;
    }
    .names button:last-child {
      translate: 2px 0;
    }
  }
</style>
