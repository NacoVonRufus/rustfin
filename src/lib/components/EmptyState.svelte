<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let {
    icon,
    title,
    text,
    action,
  }: { icon: IconName; title: string; text: string; action?: Snippet } = $props();
</script>

<div class="empty">
  <span class="mark"><Icon name={icon} size={22} /></span>
  <h2>{title}</h2>
  <p>{text}</p>
  {#if action}<div class="action">{@render action()}</div>{/if}
</div>

<style>
  .empty {
    display: grid;
    justify-items: center;
    text-align: center;
    padding: var(--space-12) var(--space-6);
  }
  .mark {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-bottom: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-surface-sunken);
    color: var(--color-ink-muted);
  }
  h2 {
    font-size: var(--text-lg);
    line-height: var(--leading-snug);
  }
  p {
    max-width: 46ch;
    margin-top: var(--space-1);
    color: var(--color-ink-muted);
  }
  .action {
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    margin-top: var(--space-6);
  }
</style>
