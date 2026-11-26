<script lang="ts">
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";
  import type { PropertyDraft } from "$lib/realty";

  // A property's fields, shared by the wizard and the Immobilier page. Validation lives in $lib/realty.
  let { value = $bindable(), errors = {} }: { value: PropertyDraft; errors?: Record<string, string> } = $props();
</script>

<!-- A heading, not a <legend>: WebKitGTK cuts the card border around a legend. -->
<fieldset aria-labelledby="titre-bien">
  <h2 class="legend" id="titre-bien"><Icon name="property" size={18} />Le bien</h2>
  <Field label="Nom" id="bien-nom" error={errors["bien-nom"]}>
    {#snippet children({ id, describedby, invalid })}
      <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.label} placeholder="Résidence principale" autocomplete="off" />
    {/snippet}
  </Field>
  <div class="pair">
    <Field label="Prix d'achat" id="bien-prix" error={errors["bien-prix"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={value.price} inputmode="decimal" placeholder="0,00" autocomplete="off" />
      {/snippet}
    </Field>
    <Field label="Date d'achat" id="bien-date" error={errors["bien-date"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.date} placeholder="jj/mm/aaaa" inputmode="numeric" autocomplete="off" />
      {/snippet}
    </Field>
  </div>
  <div class="pair">
    <Field label="Part détenue (%)" id="bien-part" hint="100 si vous en êtes seuls propriétaires" error={errors["bien-part"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.share} inputmode="numeric" maxlength="3" />
      {/snippet}
    </Field>
    <Field label="Estimation actuelle" id="bien-estimation" hint="Facultatif : sinon, le prix d'achat" error={errors["bien-estimation"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={value.estimate} inputmode="decimal" placeholder="0,00" autocomplete="off" />
      {/snippet}
    </Field>
  </div>
  <div class="pair">
    <Field label="Valorisation annuelle (%)" id="bien-valorisation" hint="Facultatif : évolution par an après la dernière estimation" error={errors["bien-valorisation"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.growth} inputmode="decimal" placeholder="1,5" autocomplete="off" />
      {/snippet}
    </Field>
  </div>
</fieldset>

<style>
  fieldset {
    display: grid;
    gap: var(--space-4);
    margin: 0;
    min-width: 0;
    border: 0;
    padding: 0;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
    color: var(--color-ink);
  }
  .legend :global(svg) {
    color: var(--color-ink-muted);
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
    align-items: start;
  }
  .amount {
    text-align: right;
  }
</style>
