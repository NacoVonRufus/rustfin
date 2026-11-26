<script lang="ts">
  import { formatCents, moneyParts } from "$lib/money";

  // size "body" keeps one run of text so table columns align; display sizes set the cents back
  // (« centimes en retrait »): euros in full ink, ",42 €" smaller and muted, so the amount reads integer-first.
  let {
    cents,
    size = "body",
    signed = false,
  }: { cents: number; size?: "body" | "lg" | "xl" | "hero"; signed?: boolean } = $props();

  const parts = $derived(moneyParts(cents, signed));
</script>

{#if size === "body"}
  <span class="money">{formatCents(cents, signed)}</span>
{:else}
  <span class="money display {size}">
    <span class="sr-only">{formatCents(cents, signed)}</span>
    <span aria-hidden="true">{parts.main}</span><span class="tail" aria-hidden="true">{parts.tail}</span>
  </span>
{/if}

<style>
  .money {
    font-variant-numeric: tabular-nums lining-nums;
    white-space: nowrap;
  }
  .display {
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-display);
    line-height: var(--leading-tight);
    color: var(--color-ink);
  }
  .lg {
    font-size: var(--text-2xl);
  }
  .xl {
    font-size: var(--text-3xl);
  }
  .hero {
    font-size: var(--text-4xl);
  }
  .tail {
    font-size: 0.6em;
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
    letter-spacing: 0;
    margin-left: 0.04em;
  }
</style>
