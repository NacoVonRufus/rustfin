<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  // A chart card: the title states the insight, the subtitle says what is plotted, and « Voir les données »
  // reveals the same numbers as an accessible table. `empty` replaces the chart with a helpful sentence.
  let {
    title,
    subtitle,
    empty,
    controls,
    children,
    table,
  }: {
    title: string;
    subtitle: string;
    empty?: string;
    controls?: Snippet;
    children: Snippet;
    table?: Snippet;
  } = $props();

  let open = $state(false);
  const id = $props.id();
</script>

<section class="card" aria-labelledby="{id}-t">
  <header>
    <div class="titles">
      <h2 id="{id}-t">{title}</h2>
      <p class="sub">{subtitle}</p>
    </div>
    <div class="actions">
      {#if controls && !empty}{@render controls()}{/if}
      {#if table && !empty}
        <button type="button" class="toggle" aria-expanded={open} aria-controls="{id}-d" onclick={() => (open = !open)}>
          <Icon name={open ? "close" : "chevronDown"} size={16} />
          {open ? "Masquer les données" : "Voir les données"}
        </button>
      {/if}
    </div>
  </header>
  {#if empty}
    <p class="empty"><Icon name="info" size={18} /><span>{empty}</span></p>
  {:else}
    {@render children()}
    {#if table && open}
      <div class="data" id="{id}-d">{@render table()}</div>
    {/if}
  {/if}
</section>

<style>
  .card {
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    padding: var(--space-5) var(--space-6);
    min-width: 0;
  }
  header {
    display: flex;
    align-items: flex-start;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--space-3) var(--space-4);
    margin-bottom: var(--space-4);
  }
  .titles {
    display: grid;
    gap: var(--space-1);
    flex: 1 1 280px;
    min-width: 0;
  }
  h2 {
    font-size: var(--text-lg);
    line-height: var(--leading-snug);
  }
  .sub {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: var(--space-2);
    margin-left: auto;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    height: 30px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-ink-secondary);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
    transition: background-color 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .toggle:hover {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  .empty {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-8) var(--space-4);
    justify-content: center;
    color: var(--color-ink-muted);
    font-size: var(--text-md);
    text-align: left;
  }
  .empty span {
    max-width: 46ch;
  }
  .data {
    margin-top: var(--space-4);
    padding-top: var(--space-4);
    border-top: 1px solid var(--color-border);
    overflow-x: auto;
  }
  /* The table views share one look: caption hidden, small figures right-aligned, hairline rules. */
  .data :global(table) {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .data :global(th),
  .data :global(td) {
    padding: var(--space-2) var(--space-3) var(--space-2) 0;
    border-bottom: 1px solid var(--color-border);
    text-align: left;
    white-space: nowrap;
  }
  .data :global(thead th) {
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .data :global(tbody th) {
    font-weight: var(--weight-medium);
  }
  .data :global(.num) {
    text-align: right;
  }
  .data :global(tfoot) :global(th),
  .data :global(tfoot) :global(td) {
    font-weight: var(--weight-semibold);
    border-bottom: 0;
  }
</style>
