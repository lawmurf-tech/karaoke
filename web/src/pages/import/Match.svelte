<!-- The video found for a Spotify link, and the choice of another one. -->
<script lang="ts">
  import { t } from '@/lib/i18n';
  import { clock } from '@/lib/ui/format';
  import Pick from '../settings/Pick.svelte';
  import { versions } from './matched';
  import type { Draft } from './store.svelte';

  let { d, onchange }: { d: Draft; onchange: (url: string) => void } = $props();
  /** In the order they were found, so the list does not jump when another one is chosen. */
  let order: string[] = [];
  const options = $derived.by(() => {
    const all = d.match ? versions(d.match) : [];
    for (const h of all) if (!order.includes(h.url)) order.push(h.url);
    return all
      .toSorted((a, b) => order.indexOf(a.url) - order.indexOf(b.url))
      .map((h) => ({
        value: h.url,
        label: [h.title, h.duration_ms ? clock(h.duration_ms) : ''].filter(Boolean).join('  '),
      }));
  });
</script>

<small>{t('import.spotify.from')}</small>
<span class="v">
  <Pick
    label={t('import.spotify.video')}
    value={d.url ?? ''}
    {options}
    disabled={d.busy || options.length < 2}
    {onchange}
  />
</span>
{#if d.match?.matched?.uncertain}<small class="warn" role="status">
    {t('import.spotify.unsure')}
  </small>{/if}

<style>
  .v {
    display: block;
    min-width: 0;
    margin: 4px 0;
  }
  .warn {
    color: var(--warn);
  }
</style>
