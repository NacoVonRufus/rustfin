<script lang="ts">
  import { onMount } from "svelte";
  import Card from "$lib/components/Card.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Money from "$lib/components/Money.svelte";
  import Delta from "$lib/components/Delta.svelte";
  import Sparkline from "$lib/components/Sparkline.svelte";
  import Chart from "$lib/components/Chart.svelte";
  import { api, type Dashboard, type Member } from "$lib/api";
  import { donutOption } from "$lib/charts";
  import { formatCents } from "$lib/money";

  let members = $state<Member[] | null>(null);
  let views = $state<Record<number, Dashboard>>({});
  let error = $state("");
  onMount(async () => {
    try {
      members = await api.listMembers();
      // One member view each, over the last 12 months (same numbers as the dashboard's member filter).
      const ds = await Promise.all(members.map((m) => api.dashboard(m.id, 12)));
      views = Object.fromEntries(ds.map((d, i) => [members![i].id!, d]));
    } catch (e) {
      error = String(e);
    }
  });
  const pct = new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 0 });
</script>

{#if members && !members.length}
  <Card>
    <EmptyState
      icon="family"
      title="Personne dans la famille pour l'instant"
      text="Ajoutez les adultes et les enfants dont vous suivez les comptes : chaque compte pourra ensuite avoir un ou plusieurs titulaires."
    >
      {#snippet action()}
        <Button href="/bienvenue?etape=famille"><Icon name="plus" size={16} />Ajouter des personnes</Button>
      {/snippet}
    </EmptyState>
  </Card>
{:else if error}
  <Card><p class="error" role="alert">Impossible de lire les données : {error}</p></Card>
{:else if members}
  <div class="famille">
    <div class="bar">
      <p class="muted">Placements de chaque membre ; un compte joint compte pour moitié chez chacun. L'immobilier et les prêts restent au niveau de la famille.</p>
      <Button variant="secondary" size="sm" href="/bienvenue?etape=famille">Modifier les membres</Button>
    </div>
    <div class="grid">
      {#each members as m (m.id)}
        {@const v = views[m.id!]}
        {@const last = v?.series.at(-1)}
        <section class="member" aria-labelledby="m-{m.id}">
          <header>
            <span class="swatch" style:background={m.color} aria-hidden="true"></span>
            <h2 id="m-{m.id}">{m.name}</h2>
            {#if m.birth_year}<span class="muted">né·e en {m.birth_year}</span>{/if}
          </header>
          {#if !v}
            <p class="muted">Chargement…</p>
          {:else if !last}
            <p class="muted">Aucun solde enregistré pour l'instant.</p>
          {:else}
            <div class="figure">
              <Money cents={last.net_cents} size="xl" />
              {#if last.mom_cents !== null}<Delta value={last.mom_cents} label="sur un mois" />{/if}
              <Sparkline values={v.series.map((p) => p.net_cents)} width={240} height={44} />
              <p class="caption">Tendance sur 12 mois</p>
            </div>
            {#if last.financial_cents > 0}
              {@const parts = v.classes.map((c, i) => ({ ...c, i, cents: last.classes[i] })).filter((c) => c.cents > 0)}
              <div class="alloc">
                <div class="donut">
                  <Chart height={132} label="Anneau : placements de {m.name} par classe d'actifs ; montants dans la liste à côté." option={(t) => donutOption(t, v.classes, last)} />
                </div>
                <table>
                  <caption class="sr-only">Placements de {m.name} par classe d'actifs</caption>
                  <tbody>
                    {#each parts as c (c.key)}
                      <tr>
                        <th scope="row"><span class="key" style:background="var(--chart-cat-{c.i + 1})" aria-hidden="true"></span>{c.label}</th>
                        <td class="num">{formatCents(c.cents)}</td>
                        <td class="num muted">{pct.format(c.cents / last.financial_cents)}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/if}
          {/if}
        </section>
      {/each}
    </div>
  </div>
{/if}

<style>
  .famille {
    display: grid;
    gap: var(--space-5);
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 420px), 1fr));
    gap: var(--space-5);
  }
  .member {
    display: grid;
    align-content: start;
    gap: var(--space-4);
    padding: var(--space-5) var(--space-6);
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    min-width: 0;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
  }
  h2 {
    font-size: var(--text-lg);
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: var(--radius-full);
    align-self: center;
  }
  .figure {
    display: grid;
    justify-items: start;
    gap: var(--space-2);
  }
  .caption {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .alloc {
    display: grid;
    grid-template-columns: 132px minmax(0, 1fr);
    gap: var(--space-4);
    align-items: center;
    padding-top: var(--space-4);
    border-top: 1px solid var(--color-border);
  }
  table {
    border-collapse: collapse;
    font-size: var(--text-sm);
    width: 100%;
  }
  th,
  td {
    padding: var(--space-1) 0;
    text-align: left;
    font-weight: var(--weight-regular);
    white-space: nowrap;
  }
  .num {
    text-align: right;
    padding-left: var(--space-3);
  }
  .key {
    display: inline-block;
    width: 10px;
    height: 10px;
    margin-right: var(--space-2);
    border-radius: var(--radius-xs);
  }
  .muted {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
  }
  .error {
    color: var(--color-danger);
  }
</style>
