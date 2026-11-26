<script lang="ts">
  import Icon from "./Icon.svelte";
  import { formatCents, formatPercent } from "$lib/money";

  // Signed change: sign + drawn arrow + colour, and the direction in words for assistive tech.
  // Colour is never the only signal. `value` is cents, or a ratio (0.021 = +2,1 %) when unit="percent";
  // unit="points" is a change between two percentages (+0,7 pt).
  let {
    value,
    unit = "cents",
    label,
    words: said,
  }: { value: number; unit?: "cents" | "percent" | "points"; label?: string; words?: string } = $props();

  const dir = $derived(value > 0 ? "up" : value < 0 ? "down" : "flat");
  const text = $derived(
    unit === "cents" ? formatCents(value, true) : unit === "points" ? formatPercent(value).replace(/\s?%$/, "\u00a0pt") : formatPercent(value),
  );
  // `words` overrides the spoken direction when the label already says it (« remboursés »).
  const words = $derived(said ?? (dir === "up" ? "en hausse" : dir === "down" ? "en baisse" : "stable"));
</script>

<span class="delta {dir}">
  <Icon name={dir} size={14} />
  <span class="value">{text}</span>
  {#if words}<span class="sr-only">{words}</span>{/if}
  {#if label}<span class="label">{label}</span>{/if}
</span>

<style>
  .delta {
    display: inline-flex;
    align-items: baseline;
    vertical-align: baseline;
    gap: 0.25em;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums lining-nums;
    white-space: nowrap;
  }
  .delta :global(svg) {
    align-self: center; /* the text, not the icon, sets the row baseline */
  }
  .up {
    color: var(--color-gain);
  }
  .down {
    color: var(--color-loss);
  }
  .flat {
    color: var(--color-ink-muted);
  }
  .label {
    margin-left: 0.2em;
    font-weight: var(--weight-regular);
    color: var(--color-ink-muted);
  }
</style>
