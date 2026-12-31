<script lang="ts">
  import { around } from './reading';
  /** A word of the lyrics with its reading above it. */
  let { text, reading }: { text: string; reading?: string | null } = $props();
  const [before, word, after] = $derived(around(text));
</script>

{#if reading}{before}<ruby>{word}<rt>{reading}</rt></ruby>{after}{:else}{text}{/if}
