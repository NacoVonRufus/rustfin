<script lang="ts">
  import type { Snippet } from "svelte";

  // Label + control + hint/error. The control is passed as a snippet receiving the ids to wire up:
  // {#snippet children({ id, describedby })}<input {id} aria-describedby={describedby} />{/snippet}
  let {
    label,
    id,
    hint,
    error,
    children,
  }: {
    label: string;
    id: string;
    hint?: string;
    error?: string;
    children: Snippet<[{ id: string; describedby: string | undefined; invalid: boolean }]>;
  } = $props();

  const describedby = $derived(error ? `${id}-error` : hint ? `${id}-hint` : undefined);
</script>

<div class="field" class:invalid={!!error}>
  <label for={id}>{label}</label>
  <div class="control">{@render children({ id, describedby, invalid: !!error })}</div>
  {#if error}
    <p class="msg error" id="{id}-error">{error}</p>
  {:else if hint}
    <p class="msg" id="{id}-hint">{hint}</p>
  {/if}
</div>

<style>
  .field {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
  }
  label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-secondary);
  }
  .field :global(:is(input, select, textarea)) {
    height: var(--control-height);
    width: 100%;
    padding: 0 var(--space-3);
    background: var(--color-surface);
    color: var(--color-ink);
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-sm);
    font-variant-numeric: tabular-nums lining-nums;
    transition:
      border-color var(--duration-fast) var(--ease-out),
      box-shadow var(--duration-fast) var(--ease-out);
  }
  /* Own chevron (same 1.75-stroke path as the icon set) instead of the platform's; masked so it takes muted ink in both themes. */
  .control {
    position: relative;
  }
  .field :global(select) {
    appearance: none;
    padding-right: var(--space-10);
    cursor: pointer;
  }
  .control:has(:global(select))::after {
    content: "";
    position: absolute;
    right: var(--space-3);
    top: 50%;
    width: 16px;
    height: 16px;
    translate: 0 -50%;
    background: var(--color-ink-muted);
    pointer-events: none;
    -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='1.75' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E") center / contain no-repeat;
    mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='1.75' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E") center / contain no-repeat;
  }
  .field :global(:is(input, select, textarea):hover) {
    border-color: var(--color-ink-faint);
  }
  .field :global(:is(input, select, textarea):focus-visible) {
    outline: none;
    border-color: var(--color-focus);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-focus) 25%, transparent);
  }
  .field :global(input::placeholder) {
    color: var(--color-ink-muted);
  }
  .invalid :global(:is(input, select, textarea)) {
    border-color: var(--color-danger);
  }
  .msg {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .error {
    color: var(--color-danger);
  }
</style>
