<script lang="ts" module>
  /** Asset classes a support can hold (keys = presets::ASSET_CLASSES), in the order users pick them. */
  export const assetClasses: [string, string][] = [
    ["fonds_euros", "Fonds euros"],
    ["actions", "Actions, UC"],
    ["immobilier", "Immobilier (SCPI…)"],
    ["liquidites", "Liquidités"],
    ["epargne_reglementee", "Épargne réglementée"],
    ["crypto", "Crypto"],
    ["autre", "Autre"],
  ];
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Preset } from "$lib/api";
  import { formatEurosWhole } from "$lib/money";

  // The French account presets as tiles, grouped by family of products. Shared by the setup wizard and
  // Comptes. Each tile has id "tuile-<kind>" so callers can return focus to it.
  let {
    presets,
    count = () => 0,
    onpick,
  }: { presets: Preset[]; count?: (kind: string) => number; onpick: (p: Preset) => void } = $props();

  const groups = [
    { label: "Comptes et livrets", kinds: ["compte_courant", "livret_a", "ldds", "lep", "livret_jeune", "pel", "cel"] },
    { label: "Bourse", kinds: ["pea", "pea_pme", "cto", "crypto"] },
    { label: "Assurance-vie, retraite et épargne salariale", kinds: ["assurance_vie", "per", "pee", "percol"] },
    { label: "Autre", kinds: ["autre"] },
  ];
  const preset = (kind: string) => presets.find((p) => p.kind === kind);
</script>

<div class="wrap">
<div class="presets">
  {#each groups as g (g.label)}
    <section class="group" aria-labelledby="groupe-{g.kinds[0]}">
      <h2 id="groupe-{g.kinds[0]}">{g.label}</h2>
      <div class="tiles">
        {#each g.kinds.map(preset).filter((p): p is Preset => !!p) as p (p.kind)}
          {@const n = count(p.kind)}
          <button type="button" class="tile" class:has={n > 0} id="tuile-{p.kind}" onclick={() => onpick(p)}>
            <span class="tile-name">{p.label}</span>
            <span class="tile-meta">
              {#if p.ceiling_cents}Plafond {formatEurosWhole(p.ceiling_cents)}{:else if p.multi_holding}Plusieurs supports{:else}Sans plafond{/if}
            </span>
            {#if n > 0}<span class="count"><Icon name="check" size={12} />{n}<span class="sr-only"> ajouté{n > 1 ? "s" : ""}</span></span>{/if}
            <span class="sr-only">, ajouter</span>
          </button>
        {/each}
      </div>
    </section>
  {/each}
</div>
</div>

<style>
  .wrap {
    container-type: inline-size;
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-6) var(--space-8);
  }
  @container (max-width: 680px) {
    .presets {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .group:first-child {
    grid-column: 1 / -1;
  }
  h2 {
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
    color: var(--color-ink-secondary);
  }
  .tiles {
    margin-top: var(--space-2);
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
    gap: var(--space-2);
  }
  .tile {
    position: relative;
    display: grid;
    gap: 2px;
    text-align: left;
    padding: var(--space-3) var(--space-4);
    background: var(--color-surface);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    box-shadow: 0 1px 2px rgb(16 24 40 / 0.04);
    cursor: pointer;
    transition: border-color var(--duration-fast) var(--ease-out), background-color var(--duration-fast) var(--ease-out);
  }
  .tile:hover {
    border-color: var(--color-border-strong);
    background: var(--color-surface-sunken);
  }
  .tile.has {
    border-color: var(--color-ink-secondary);
  }
  .tile-name {
    font-weight: var(--weight-medium);
  }
  .tile.has .tile-name {
    padding-right: var(--space-8);
  }
  .tile-meta {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .count {
    position: absolute;
    top: var(--space-2);
    right: var(--space-2);
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: var(--color-ink-secondary);
    color: var(--color-surface);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
  }
</style>
