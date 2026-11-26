<script lang="ts">
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";
  import Money from "./Money.svelte";
  import { api, type Property } from "$lib/api";
  import { toLoan, type LoanDraft } from "$lib/realty";

  // A loan's fields and its live instalment, shared by the wizard and the Immobilier page.
  // `properties`: when there are several, a select links the loan to the one it finances.
  let {
    value = $bindable(),
    errors = {},
    properties = [],
  }: { value: LoanDraft; errors?: Record<string, string>; properties?: Property[] } = $props();

  const typed = $derived(toLoan(value));
  let payment = $state<number | null>(null);
  let seq = 0;
  $effect(() => {
    const l = typed;
    const n = ++seq;
    if (!l) {
      payment = null;
      return;
    }
    api.loanPayment(l).then(
      (p) => n === seq && (payment = p),
      () => n === seq && (payment = null),
    );
  });
</script>

<fieldset aria-labelledby="titre-pret">
  <h2 class="legend" id="titre-pret"><Icon name="accounts" size={18} />Le prêt</h2>
  <div class="pair">
    <Field label="Nom" id="pret-nom" error={errors["pret-nom"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.label} placeholder="Prêt immobilier" autocomplete="off" />
      {/snippet}
    </Field>
    {#if properties.length > 1}
      <Field label="Bien financé" id="pret-bien">
        {#snippet children({ id, describedby })}
          <select {id} aria-describedby={describedby} bind:value={value.propertyId}>
            <option value={null}>Aucun</option>
            {#each properties as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
          </select>
        {/snippet}
      </Field>
    {/if}
  </div>
  <div class="pair">
    <Field label="Montant emprunté" id="pret-montant" error={errors["pret-montant"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={value.amount} inputmode="decimal" placeholder="0,00" autocomplete="off" />
      {/snippet}
    </Field>
    <Field label="Taux annuel (%)" id="pret-taux" hint="Hors assurance" error={errors["pret-taux"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.rate} inputmode="decimal" placeholder="3,45" autocomplete="off" />
      {/snippet}
    </Field>
  </div>
  <div class="pair">
    <Field label="Durée (années)" id="pret-duree" error={errors["pret-duree"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.years} inputmode="decimal" placeholder="25" autocomplete="off" />
      {/snippet}
    </Field>
    <Field label="Déblocage des fonds" id="pret-debut" hint="Mois et année, mm/aaaa" error={errors["pret-debut"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={value.start} placeholder="06/2021" inputmode="numeric" autocomplete="off" />
      {/snippet}
    </Field>
  </div>
  <div class="pair">
    <Field label="Assurance par mois" id="pret-assurance" hint="Facultatif : cotisation de l'assurance emprunteur" error={errors["pret-assurance"]}>
      {#snippet children({ id, describedby, invalid })}
        <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={value.insurance} inputmode="decimal" placeholder="0,00" autocomplete="off" />
      {/snippet}
    </Field>
  </div>
  <div class="payment" aria-live="polite">
    <span class="payment-label">Mensualité</span>
    {#if payment !== null && typed}
      <Money cents={payment} size="lg" />
      <span class="muted small">hors assurance, calculée sur {typed.months} mois</span>
      {#if typed.insurance_cents_per_month}
        <span class="small">soit <Money cents={payment + typed.insurance_cents_per_month} /> assurance comprise</span>
      {/if}
    {:else}
      <span class="muted">Complétez ou corrigez les champs du prêt pour la calculer.</span>
    {/if}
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
  .payment {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-surface-sunken);
  }
  .payment-label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .muted {
    color: var(--color-ink-muted);
  }
  .small {
    font-size: var(--text-sm);
  }
</style>
