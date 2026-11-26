<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    actions,
    children,
    padded = true,
  }: { title?: string; actions?: Snippet; children: Snippet; padded?: boolean } = $props();
</script>

<section class="card" class:padded>
  {#if title || actions}
    <header>
      {#if title}<h2>{title}</h2>{/if}
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </header>
  {/if}
  {@render children()}
</section>

<style>
  .card {
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    min-width: 0;
  }
  .padded {
    padding: var(--space-5) var(--space-6);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    margin-bottom: var(--space-4);
  }
  .card:not(.padded) > header {
    padding: var(--space-5) var(--space-6) 0;
  }
  h2 {
    font-size: var(--text-lg);
    line-height: var(--leading-snug);
  }
  .actions {
    display: flex;
    gap: var(--space-2);
  }
</style>
