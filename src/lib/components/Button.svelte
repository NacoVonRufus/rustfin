<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  // With href it renders a link styled as a button (navigation); otherwise a real <button>.
  let {
    variant = "primary",
    size = "md",
    href,
    children,
    ...rest
  }: HTMLButtonAttributes & {
    variant?: "primary" | "secondary" | "ghost";
    size?: "sm" | "md";
    href?: string;
    children: Snippet;
  } = $props();
</script>

{#if href}
  <a class="btn {variant} {size}" {href} id={rest.id}>{@render children()}</a>
{:else}
  <button class="btn {variant} {size}" type="button" {...rest}>{@render children()}</button>
{/if}

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    height: var(--control-height);
    padding: 0 var(--space-4);
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font-size: var(--text-md);
    font-weight: var(--weight-medium);
    line-height: 1;
    text-decoration: none;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      border-color var(--duration-fast) var(--ease-out),
      box-shadow var(--duration-fast) var(--ease-out);
  }
  .sm {
    height: var(--control-height-sm);
    padding: 0 var(--space-3);
    font-size: var(--text-sm);
  }
  .primary {
    background: var(--color-accent-solid);
    color: var(--color-on-accent);
    box-shadow: 0 1px 2px rgb(16 24 40 / 0.08);
  }
  .primary:hover {
    background: var(--color-accent-solid-hover);
  }
  .secondary {
    background: var(--color-surface);
    color: var(--color-ink);
    border-color: var(--color-border-strong);
    box-shadow: 0 1px 2px rgb(16 24 40 / 0.04);
  }
  .secondary:hover {
    background: var(--color-surface-sunken);
  }
  .ghost {
    background: transparent;
    color: var(--color-ink-secondary);
  }
  .ghost:hover {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  .btn:active {
    transform: translateY(1px);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
    transform: none;
  }
</style>
