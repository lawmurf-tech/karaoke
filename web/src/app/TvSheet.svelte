<script lang="ts">
  import { Cast } from '@lucide/svelte';
  import { t } from '@/lib/i18n';
  import { playable } from '@/lib/state/playable';
  import { session } from '@/lib/state/session.svelte';
  import Button from '@/lib/ui/Button.svelte';
  import Sheet from '@/lib/ui/Sheet.svelte';
  import { canPresent, tv } from './tv.svelte';
  let { open = $bindable(false) }: { open?: boolean } = $props();
  const links = $derived(playable(session.info, location, '/'));
</script>

<Sheet bind:open title={t('stage.tv.title')}>
  <div class="tv">
    {#if tv.on}
      <p>{t('stage.tv.on')}</p>
      <Button wide onclick={() => tv.stop()}>{t('stage.tv.stop')}</Button>
    {:else}
      {#if !isSecureContext}
        <p>{t('stage.tv.insecure')}</p>
        <Button variant="primary" wide onclick={() => location.assign(links.here)}>
          {t('stage.problem.here')}
        </Button>
      {:else if canPresent(location)}
        <p>{t('stage.tv.why')}</p>
        <Button
          variant="primary"
          wide
          busy={tv.busy}
          onclick={async () => {
            if (await tv.start()) open = false;
          }}
        >
          <Cast size={20} />{t('stage.tv.go')}
        </Button>
        <p class="dim">{t('stage.tv.mics')}</p>
      {/if}
      <h3>{t('stage.tv.menu')}</h3>
      <ol>
        <li>{t('stage.tv.step_stage')}</li>
        <li>{t('stage.tv.step_menu')}</li>
        <li>{t('stage.tv.step_pick')}</li>
      </ol>
    {/if}
  </div>
</Sheet>

<style>
  .tv {
    display: grid;
    gap: 14px;
  }
  h3 {
    margin-top: 14px;
  }
  ol {
    display: grid;
    gap: 8px;
    padding-left: 1.4em;
    list-style: decimal;
  }
</style>
