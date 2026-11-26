<script lang="ts">
  import { onMount } from "svelte";
  import Card from "$lib/components/Card.svelte";
  import Button from "$lib/components/Button.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Money from "$lib/components/Money.svelte";
  import Delta from "$lib/components/Delta.svelte";
  import Sparkline from "$lib/components/Sparkline.svelte";
  import Chart from "$lib/components/Chart.svelte";
  import ChartCard from "$lib/components/ChartCard.svelte";
  import { api, type Dashboard, type Member, type Node, type PropertyEquity } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { formatCents, formatEurosWhole, formatPercent } from "$lib/money";
  import { radiogroup } from "$lib/radiogroup";
  import {
    deltasOption, equityOption, evolutionOption, investedOption, memberKindOption, monthLong, sunburstOption, treemapOption, visibleClasses,
  } from "$lib/charts";

  const periods = [
    { months: 6, label: "6 mois", phrase: "sur 6 mois" },
    { months: 12, label: "1 an", phrase: "sur 1 an" },
    { months: 36, label: "3 ans", phrase: "sur 3 ans" },
    { months: null, label: "Tout", phrase: "depuis le début du suivi" },
  ] as const;
  const REGULATED = ["livret_a", "ldds", "lep", "livret_jeune", "pel", "cel"];

  let members = $state<Member[]>([]);
  let member = $state<number | null>(null);
  let period = $state<(typeof periods)[number]>(periods[1]);
  let real = $state(false); // euros of the latest month, inflation removed (INSEE index)
  let dash = $state<Dashboard | null>(null);
  let notes = $state<Record<string, string>>({});
  let loading = $state(true);
  let error = $state("");
  let allocView = $state<"sunburst" | "treemap">("sunburst");
  let picked = $state<{ row: number; col: number } | null>(null);

  onMount(async () => {
    try {
      const [ms, ns] = await Promise.all([api.listMembers(), api.listNotes()]);
      members = ms;
      notes = Object.fromEntries(ns.map((n) => [n.month, n.text]));
    } catch (e) {
      error = String(e);
    }
  });

  // Every chart reads the same slice: a filter change refetches once, the previous render stays dimmed meanwhile.
  let ticket = 0;
  $effect(() => {
    const t = ++ticket;
    const [m, n, r] = [member, period.months, real];
    loading = true;
    api
      .dashboard(m, n, r)
      .then((d) => {
        if (t !== ticket) return;
        dash = d;
        picked = null;
      })
      .catch((e) => (error = String(e)))
      .finally(() => t === ticket && (loading = false));
  });

  const pct0 = new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 0 });
  const pct1 = new Intl.NumberFormat("fr-FR", { style: "percent", minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const who = $derived(members.find((m) => m.id === member));
  const series = $derived(dash?.series ?? []);
  const forecast = $derived(dash?.forecast ?? []);
  const last = $derived(series.at(-1) ?? null);
  const prev = $derived(series.at(-2) ?? null);
  const twoMonths = $derived(series.length >= 2);
  const notEnough = "Il faut au moins deux mois de soldes pour tracer une évolution. Elle apparaîtra après la prochaine saisie du mois.";
  const scope = $derived(who ? `de ${who.name}` : "de la famille");

  /** Change as a share of the starting amount (null when the base is not positive). */
  const ratio = (change: number | null, now: number) => (change === null || now - change <= 0 ? null : change / (now - change));

  // ---------- insight titles ----------
  const evoTitle = $derived.by(() => {
    if (!last || !twoMonths) return "Évolution du patrimoine";
    const d = last.net_cents - series[0].net_cents;
    const verb = d > 0 ? "a progressé de" : d < 0 ? "a reculé de" : "est resté stable";
    return `Le patrimoine net ${scope} ${verb}${d ? ` ${formatEurosWhole(Math.abs(d))}` : ""} ${period.phrase}`;
  });
  const matrixTop = $derived.by(() => {
    const m = dash?.matrix;
    if (!m) return null;
    let best = { r: -1, c: -1, v: 0 };
    m.cells.forEach((row, r) => row.forEach((v, c) => v > best.v && (best = { r, c, v })));
    return best.r < 0 ? null : best;
  });
  const deltaTitle = $derived.by(() => {
    const m = dash?.deltas;
    if (!m?.cols.length) return "Variations mensuelles";
    const totals = m.col_totals.map((v, i) => ({ v, i }));
    const best = totals.reduce((a, b) => (b.v > a.v ? b : a));
    const worst = totals.reduce((a, b) => (b.v < a.v ? b : a));
    const name = (i: number) => monthLong(m.cols[i].key);
    const up = best.v > 0 ? `Meilleur mois : ${name(best.i)} (${formatEurosWhole(best.v).replace(/^/, "+")})` : "Aucun mois en hausse";
    const down = worst.v < 0 ? `plus forte baisse en ${name(worst.i)}` : "aucun mois en baisse";
    return `${up}, ${down}`;
  });
  const allocTitle = $derived.by(() => {
    const root = dash?.tree;
    if (!root || root.value_cents <= 0) return "Répartition des placements";
    const kids = who ? root.children.flatMap((c) => c.children) : root.children;
    const top = kids.reduce<Node | null>((a, b) => (!a || b.value_cents > a.value_cents ? b : a), null);
    if (!top) return "Répartition des placements";
    const share = pct0.format(top.value_cents / root.value_cents);
    return who ? `${top.label} pèse ${share} des placements de ${who.name}` : `${top.label} détient ${share} des placements de la famille`;
  });
  const equities = $derived(dash?.equity ?? []);
  const propertyTitle = (e: PropertyEquity) => {
    const p = e.points.filter((p) => !p.projected).at(-1);
    if (!p) return "Immobilier";
    const share = p.value_cents > 0 ? `, soit ${pct0.format(p.equity_cents / p.value_cents)} de sa valeur` : "";
    return `Votre part nette de «\u202f${e.label}\u202f» : ${formatEurosWhole(p.equity_cents)}${share}`;
  };
  const ceilings = $derived(dash?.ceilings ?? []);
  const ceilingTitle = $derived.by(() => {
    const livrets = ceilings.filter((c) => REGULATED.includes(c.kind));
    if (!livrets.length) return "Plafonds";
    const room = livrets.reduce((s, c) => s + c.remaining_cents, 0);
    const full = livrets.filter((c) => c.fill_ratio >= 1).length;
    if (room === 0) return "Tous les livrets réglementés sont au plafond";
    return `Encore ${formatEurosWhole(room)} de versements possibles sur les livrets${full ? ` (${full} au plafond)` : ""}`;
  });

  const investments = $derived(dash?.investments ?? []);
  const invested = $derived(investments.reduce((s, i) => s + i.deposits_cents, 0));
  const investedGain = $derived(investments.reduce((s, i) => s + i.gain_cents, 0));
  const investedTitle = $derived.by(() => {
    if (!investments.length) return "Plus-values des placements";
    const verb = investedGain >= 0 ? "rapportent" : "perdent";
    const pct = invested > 0 ? ` (${pct1.format(Math.abs(investedGain) / invested)})` : "";
    return `Les placements suivis ${verb} ${formatEurosWhole(Math.abs(investedGain))}${pct} sur ${formatEurosWhole(invested)} versés`;
  });

  // ---------- matrix click → accounts behind the cell ----------
  const pickedAccounts = $derived.by(() => {
    const m = dash?.matrix;
    if (!picked || !m) return [];
    const mid = Number(m.rows[picked.row].key);
    const kind = m.cols[picked.col].key;
    return (dash?.cell_accounts ?? []).filter((a) => a.member_id === mid && a.kind === kind);
  });
  const pickedLabel = $derived(picked && dash?.matrix ? `${dash.matrix.rows[picked.row].label} · ${dash.matrix.cols[picked.col].label}` : "");

  const shown = $derived(dash ? visibleClasses(dash.classes, series) : []);
  const hasDebt = $derived(series.some((p) => p.debt_cents !== 0));

  const flatTree = $derived.by(() => {
    const out: { depth: number; label: string; cents: number }[] = [];
    const walk = (n: Node, depth: number) => {
      out.push({ depth, label: n.label, cents: n.value_cents });
      n.children.forEach((c) => walk(c, depth + 1));
    };
    dash?.tree?.children.forEach((c) => walk(c, 0));
    return out;
  });
</script>

{#if error}
  <Card><p class="error" role="alert">Impossible de lire les données : {error}</p></Card>
{:else if dash && !dash.month}
  <Card>
    <EmptyState
      icon="entry"
      title="Aucun solde enregistré pour l'instant"
      text="Le patrimoine net de {app.family?.name ?? 'la famille'} s'affichera ici dès qu'un compte aura un solde."
    >
      {#snippet action()}
        <Button href="/bienvenue?etape=comptes">Ajouter des comptes et leurs soldes <Icon name="arrowRight" size={16} /></Button>
      {/snippet}
    </EmptyState>
  </Card>
{:else if dash && last}
  <div class="page" class:loading aria-busy={loading}>
    <div class="filters" role="group" aria-label="Filtres du tableau de bord">
      <div class="filter">
        <span class="filter-label" id="f-membre">Membre</span>
        <div class="seg" use:radiogroup role="radiogroup" aria-labelledby="f-membre">
          <button type="button" role="radio" aria-checked={member === null} onclick={() => (member = null)}>Famille</button>
          {#each members as m (m.id)}
            <button type="button" role="radio" aria-checked={member === m.id} onclick={() => (member = m.id)}>
              <span class="dot" style:background={m.color} aria-hidden="true"></span>{m.name}
            </button>
          {/each}
        </div>
      </div>
      <div class="filter">
        <span class="filter-label" id="f-periode">Période</span>
        <div class="seg" use:radiogroup role="radiogroup" aria-labelledby="f-periode">
          {#each periods as p (p.label)}
            <button type="button" role="radio" aria-checked={period === p} onclick={() => (period = p)}>{p.label}</button>
          {/each}
        </div>
      </div>
      <div class="filter">
        <span class="filter-label" id="f-euros">Montants</span>
        <div class="seg" use:radiogroup role="radiogroup" aria-labelledby="f-euros">
          <button type="button" role="radio" aria-checked={!real} onclick={() => (real = false)}>Courants</button>
          <button type="button" role="radio" aria-checked={real} onclick={() => (real = true)}
            title="Montants passés corrigés de l'inflation (indice INSEE)">Hors inflation</button>
        </div>
      </div>
    </div>

    <section class="kpis" aria-label="Chiffres clés">
      <div class="tile hero">
        <div class="hero-head">
          <h2 class="label">Patrimoine net {scope}</h2>
          <p class="note">Soldes à fin {monthLong(dash.month!)}{#if real} · passé corrigé de l'inflation{/if}</p>
        </div>
        <Money cents={last.net_cents} size="hero" />
        <div class="hero-foot">
          {#if last.mom_cents !== null}<Delta value={last.mom_cents} label="sur un mois" />{/if}
          <Sparkline values={series.map((p) => p.net_cents)} width={260} height={56} />
        </div>
        <dl class="parts">
          <div><dt>Placements</dt><dd><Money cents={last.financial_cents} /></dd></div>
          {#if !who}
            <div><dt>Immobilier</dt><dd><Money cents={last.property_cents} /></dd></div>
            <div><dt>Prêts</dt><dd><Money cents={-last.debt_cents} /></dd></div>
          {/if}
        </dl>
      </div>
      <div class="tile">
        <h2 class="label">Variation du mois</h2>
        {#if last.mom_cents === null}
          <p class="value muted">—<span class="sr-only">pas encore de données</span></p>
          <p class="note">Premier mois saisi</p>
        {:else}
          <p class="value"><Money cents={last.mom_cents} signed size="lg" /></p>
          {@const r = ratio(last.mom_cents, last.net_cents)}
          {#if r !== null}<Delta value={r} unit="percent" label="du patrimoine" />{/if}
        {/if}
        <Sparkline values={series.map((p) => p.mom_cents)} />
      </div>
      <div class="tile">
        <h2 class="label">Depuis janvier</h2>
        {#if last.ytd_cents === null}
          <p class="value muted">—<span class="sr-only">pas encore de données</span></p>
          <p class="note">Pas de solde en décembre dernier</p>
        {:else}
          <p class="value"><Money cents={last.ytd_cents} signed size="lg" /></p>
          {@const r = ratio(last.ytd_cents, last.net_cents)}
          {#if r !== null}<Delta value={r} unit="percent" label="depuis le 1er janvier" />{/if}
        {/if}
        <Sparkline values={series.map((p) => p.ytd_cents)} />
      </div>
      <div class="tile">
        <h2 class="label">Dette restante</h2>
        {#if who}
          <p class="value muted">—</p>
          <p class="note">Les prêts appartiennent à la famille, pas à un membre</p>
        {:else}
          <p class="value"><Money cents={last.debt_cents} size="lg" /></p>
          {#if prev && last.debt_cents > 0}<Delta value={prev.debt_cents - last.debt_cents} label={prev.debt_cents >= last.debt_cents ? "remboursés sur un mois" : "empruntés sur un mois"} words="" />{/if}
          <Sparkline values={series.map((p) => p.debt_cents)} />
        {/if}
      </div>
      <div class="tile">
        <h2 class="label">Épargne réglementée remplie</h2>
        {#if last.regulated_fill === null}
          <p class="value muted">—</p>
          <p class="note">Aucun livret réglementé</p>
        {:else}
          <p class="value big">{pct0.format(last.regulated_fill)}</p>
          {#if prev?.regulated_fill != null}<Delta value={last.regulated_fill - prev.regulated_fill} unit="points" label="de remplissage sur un mois" />{/if}
          <Sparkline values={series.map((p) => p.regulated_fill)} />
        {/if}
      </div>
    </section>

    <ChartCard
      title={evoTitle}
      subtitle="Placements par classe d'actifs et immobilier empilés, prêts en négatif ; la ligne est le patrimoine net (actifs − dettes).{forecast.length ? ' Pointillés : prévision sur 12 mois, selon la tendance récente et les variations saisonnières des années passées ; immobilier et prêts selon la valorisation et l’échéancier.' : ''}"
      empty={twoMonths ? undefined : notEnough}
    >
      <Chart
        height={340}
        label="Graphique en aires empilées : évolution du patrimoine {scope} {period.phrase}, par classe d'actifs, avec la ligne du patrimoine net{forecast.length ? ', prolongée en pointillés par une prévision sur 12 mois' : ''}. Les valeurs sont dans le tableau « Voir les données »."
        option={(t) => evolutionOption(t, series, dash!.classes, forecast, notes)}
      />
      {#snippet table()}
        <table>
          <caption class="sr-only">Évolution du patrimoine {scope}, par mois</caption>
          <thead>
            <tr>
              <th scope="col">Mois</th>
              {#each shown as c (c.key)}<th scope="col" class="num">{c.label}</th>{/each}
              {#if hasDebt}<th scope="col" class="num">Dette restante</th>{/if}
              <th scope="col" class="num">Patrimoine net</th>
            </tr>
          </thead>
          <tbody>
            {#each series as p (p.month)}
              <tr>
                <th scope="row">{monthLong(p.month)}</th>
                {#each shown as c (c.key)}<td class="num">{formatCents(p.classes[c.i])}</td>{/each}
                {#if hasDebt}<td class="num">{formatCents(-p.debt_cents)}</td>{/if}
                <td class="num"><strong>{formatCents(p.net_cents)}</strong></td>
              </tr>
            {/each}
            {#each forecast as f (f.month)}
              <tr class="forecast">
                <th scope="row">{monthLong(f.month)} (prévision)</th>
                <td class="num" colspan={shown.length}>Placements {formatCents(f.financial_cents)}{#if f.property_cents} · immobilier {formatCents(f.property_cents)}{/if}</td>
                {#if hasDebt}<td class="num">{formatCents(-f.debt_cents)}</td>{/if}
                <td class="num"><strong>{formatCents(f.net_cents)}</strong></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </ChartCard>

    {#if dash.matrix}
      {@const m = dash.matrix}
      <ChartCard
        title={matrixTop ? `Le plus gros poste : ${m.cols[matrixTop.c].label} de ${m.rows[matrixTop.r].label} (${formatEurosWhole(matrixTop.v)})` : "Qui détient quoi"}
        subtitle="Montant détenu par chaque membre dans chaque type de compte, à fin {monthLong(dash.month!)}. Un compte joint est partagé à parts égales. Cliquez sur une case pour voir ses comptes."
      >
        <Chart
          height={Math.max(140, 56 + m.rows.length * 52)}
          label="Carte de chaleur : montants par membre et par type de compte. Plus la case est foncée, plus le montant est élevé ; chaque case affiche son montant."
          option={(t) => memberKindOption(t, m)}
          onclick={(e) => {
            const v = (e.data as { value: [number, number, number] }).value;
            picked = { row: v[1], col: v[0] };
          }}
        />
        {#if picked}
          <div class="picked" aria-live="polite">
            <div class="picked-head">
              <h3>{pickedLabel}</h3>
              <button type="button" class="icon-btn" aria-label="Fermer la liste" onclick={() => (picked = null)}><Icon name="close" size={16} /></button>
            </div>
            {#if pickedAccounts.length}
              <ul>
                {#each pickedAccounts as a (a.account_id)}
                  <li><a href="/comptes">{a.label}</a><Money cents={a.cents} /></li>
                {/each}
              </ul>
            {:else}
              <p class="note">Aucun compte de ce type pour ce membre.</p>
            {/if}
          </div>
        {/if}
        {#snippet table()}
          <table>
            <caption class="sr-only">Montants par membre et type de compte. Chaque montant ouvre la liste de ses comptes.</caption>
            <thead>
              <tr><th scope="col">Membre</th>{#each m.cols as c (c.key)}<th scope="col" class="num">{c.label}</th>{/each}<th scope="col" class="num">Total</th></tr>
            </thead>
            <tbody>
              {#each m.rows as r, ri (r.key)}
                <tr>
                  <th scope="row">{r.label}</th>
                  {#each m.cols as c, ci (c.key)}
                    <td class="num">
                      {#if m.cells[ri][ci]}
                        <button type="button" class="cell-btn" onclick={() => (picked = { row: ri, col: ci })}>{formatCents(m.cells[ri][ci])}</button>
                      {:else}<span class="muted">—</span>{/if}
                    </td>
                  {/each}
                  <td class="num">{formatCents(m.row_totals[ri])}</td>
                </tr>
              {/each}
            </tbody>
            {#if m.rows.length > 1}
              <tfoot>
                <tr><th scope="row">Total</th>{#each m.col_totals as v, i (i)}<td class="num">{formatCents(v)}</td>{/each}<td class="num">{formatCents(m.row_totals.reduce((a, b) => a + b, 0))}</td></tr>
              </tfoot>
            {/if}
          </table>
        {/snippet}
      </ChartCard>
    {/if}

    {#if dash.deltas}
      {@const m = dash.deltas}
      {@const grand = m.col_totals.reduce((a, b) => a + b, 0)}
      <ChartCard
        title={twoMonths ? deltaTitle : "Variations mensuelles"}
        subtitle="Variation de chaque compte d'un mois sur l'autre, en euros (k = milliers). Vert : hausse, orangé : baisse, gris : stable."
        empty={twoMonths ? undefined : notEnough}
      >
        <Chart
          height={56 + (m.rows.length + 1) * 38}
          label="Carte de chaleur divergente : variation mensuelle de chaque compte, centrée sur zéro. Chaque case affiche la variation signée."
          option={(t) => deltasOption(t, m)}
        />
        {#snippet table()}
          <table>
            <caption class="sr-only">Variation mensuelle par compte</caption>
            <thead>
              <tr><th scope="col">Compte</th>{#each m.cols as c (c.key)}<th scope="col" class="num">{monthLong(c.key)}</th>{/each}<th scope="col" class="num">Total</th><th scope="col" class="num">Moyenne / mois</th></tr>
            </thead>
            <tbody>
              {#each m.rows as r, ri (r.key)}
                <tr><th scope="row">{r.label}</th>{#each m.cells[ri] as v, ci (ci)}<td class="num">{formatCents(v, true)}</td>{/each}<td class="num">{formatCents(m.row_totals[ri], true)}</td><td class="num">{formatCents(Math.round(m.row_totals[ri] / Math.max(1, m.cols.length)), true)}</td></tr>
              {/each}
            </tbody>
            <tfoot>
              <tr><th scope="row">Total</th>{#each m.col_totals as v, i (i)}<td class="num">{formatCents(v, true)}</td>{/each}<td class="num">{formatCents(grand, true)}</td><td class="num">{formatCents(Math.round(grand / Math.max(1, m.cols.length)), true)}</td></tr>
            </tfoot>
          </table>
        {/snippet}
      </ChartCard>
    {/if}

    <div class="pair">
      {#if dash.tree}
        {@const root = dash.tree}
        <ChartCard
          title={allocTitle}
          subtitle="Membre › compte › support, à fin {monthLong(dash.month!)}. Cliquez sur une part pour zoomer, sur le centre pour revenir."
          empty={root.value_cents > 0 ? undefined : "Aucun placement à répartir ce mois-ci."}
        >
          {#snippet controls()}
            <div class="seg small" use:radiogroup role="radiogroup" aria-label="Forme du graphique">
              <button type="button" role="radio" aria-checked={allocView === "sunburst"} onclick={() => (allocView = "sunburst")}>Anneaux</button>
              <button type="button" role="radio" aria-checked={allocView === "treemap"} onclick={() => (allocView = "treemap")}>Rectangles</button>
            </div>
          {/snippet}
          {#key allocView}
            <Chart
              height={360}
              label="{allocView === 'sunburst' ? 'Diagramme en anneaux' : 'Carte proportionnelle'} : répartition des placements {scope} par membre, compte et support."
              option={(t) => (allocView === "sunburst" ? sunburstOption(t, root, members) : treemapOption(t, root, members))}
            />
          {/key}
          {#snippet table()}
            <table>
              <caption class="sr-only">Répartition des placements {scope}</caption>
              <thead><tr><th scope="col">Membre, compte, support</th><th scope="col" class="num">Montant</th><th scope="col" class="num">Part</th></tr></thead>
              <tbody>
                {#each flatTree as n, i (i)}
                  <tr class="depth-{n.depth}">
                    <th scope="row" style:padding-left="{n.depth * 16}px">{n.label}</th>
                    <td class="num">{formatCents(n.cents)}</td>
                    <td class="num">{root.value_cents > 0 ? pct1.format(n.cents / root.value_cents) : "—"}</td>
                  </tr>
                {/each}
              </tbody>
              <tfoot><tr><th scope="row">Total</th><td class="num">{formatCents(root.value_cents)}</td><td class="num">{pct1.format(1)}</td></tr></tfoot>
            </table>
          {/snippet}
        </ChartCard>
      {/if}

      {#if who}
        <ChartCard title="Immobilier" subtitle="Valeur du bien et capital restant dû." empty="L'immobilier et ses prêts appartiennent à la famille : ils ne sont pas répartis par membre. Choisissez « Famille » pour les voir." >
          <div></div>
        </ChartCard>
      {:else if equities.length}
        {#each equities as e (e.property_id)}
        <ChartCard
          title={propertyTitle(e)}
          subtitle="Valeur de la part de la famille et capital restant dû ; la bande entre les deux est votre part nette. La zone grisée est une projection : valorisation annuelle du bien et échéancier du prêt."
          empty={e.points.length >= 2 ? undefined : notEnough}
        >
          <Chart
            height={360}
            label="Courbes : valeur de « {e.label} » et capital restant dû {period.phrase}, puis projetés selon la valorisation annuelle et l'échéancier ; la surface entre les deux est la part nette. Repère sur le mois en cours, zone grisée pour la projection."
            option={(t) => equityOption(t, e, dash!.month)}
          />
          {#snippet table()}
            <table>
              <caption class="sr-only">Valeur, capital restant dû et part nette de {e.label}</caption>
              <thead><tr><th scope="col">Mois</th><th scope="col" class="num">Valeur</th><th scope="col" class="num">Capital restant dû</th><th scope="col" class="num">Part nette</th></tr></thead>
              <tbody>
                {#each e.points as p (p.month)}
                  <tr><th scope="row">{monthLong(p.month)}{p.projected ? " (projection)" : ""}</th><td class="num">{formatCents(p.value_cents)}</td><td class="num">{formatCents(p.outstanding_cents)}</td><td class="num">{formatCents(p.equity_cents)}</td></tr>
                {/each}
              </tbody>
            </table>
          {/snippet}
        </ChartCard>
        {/each}
      {:else}
        <ChartCard title="Immobilier" subtitle="Valeur du bien et capital restant dû." empty="Aucun bien immobilier suivi. Ajoutez-le dans Immobilier & prêts pour voir votre part nette évoluer.">
          <div></div>
        </ChartCard>
      {/if}
    </div>

    <ChartCard
      title={investedTitle}
      subtitle="Valeur des comptes d'investissement face au total versé saisi chaque mois ; l'écart est la plus-value."
      empty={investments.length ? undefined : "Saisissez le « Total versé » d'un PEA, compte-titres ou assurance-vie dans Saisie du mois pour suivre sa plus-value."}
    >
      {#if series.filter((p) => p.invested_cents || p.invested_value_cents).length >= 2}
        <Chart
          height={300}
          label="Courbes : valeur des placements suivis et total versé {period.phrase} ; l'écart entre les deux est la plus-value."
          option={(t) => investedOption(t, series)}
        />
      {/if}
      <table class="gains">
        <caption class="sr-only">Plus-value par compte à fin {monthLong(dash.month!)}</caption>
        <thead><tr><th scope="col">Compte</th><th scope="col" class="num">Versé</th><th scope="col" class="num">Valeur</th><th scope="col" class="num">Plus-value</th><th scope="col" class="num">%</th></tr></thead>
        <tbody>
          {#each investments as i (i.account_id)}
            <tr>
              <th scope="row">{i.label}</th>
              <td class="num"><Money cents={i.deposits_cents} /></td>
              <td class="num"><Money cents={i.value_cents} /></td>
              <td class="num"><Delta value={i.gain_cents} words={i.gain_cents > 0 ? "plus-value" : i.gain_cents < 0 ? "moins-value" : "stable"} /></td>
              <td class="num muted">{i.gain_ratio === null ? "—" : formatPercent(i.gain_ratio)}</td>
            </tr>
          {/each}
        </tbody>
        {#if investments.length > 1}
          <tfoot>
            <tr>
              <th scope="row">Total</th>
              <td class="num"><Money cents={invested} /></td>
              <td class="num"><Money cents={invested + investedGain} /></td>
              <td class="num"><Delta value={investedGain} words={investedGain > 0 ? "plus-value" : investedGain < 0 ? "moins-value" : "stable"} /></td>
              <td class="num muted">{invested > 0 ? formatPercent(investedGain / invested) : "—"}</td>
            </tr>
          </tfoot>
        {/if}
      </table>
      {#snippet table()}
        <table>
          <caption class="sr-only">Valeur et total versé des placements suivis, par mois</caption>
          <thead><tr><th scope="col">Mois</th><th scope="col" class="num">Total versé</th><th scope="col" class="num">Valeur</th><th scope="col" class="num">Plus-value</th></tr></thead>
          <tbody>
            {#each series.filter((p) => p.invested_cents || p.invested_value_cents) as p (p.month)}
              <tr><th scope="row">{monthLong(p.month)}</th><td class="num">{formatCents(p.invested_cents)}</td><td class="num">{formatCents(p.invested_value_cents)}</td><td class="num">{formatCents(p.invested_value_cents - p.invested_cents)}</td></tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </ChartCard>

    <ChartCard
      title={ceilingTitle}
      subtitle="Remplissage de chaque compte plafonné à fin {monthLong(dash.month!)}.{ceilings.some((c) => c.kind.startsWith('pea')) ? ' Le PEA est mesuré sur le total versé saisi, à défaut sur sa valeur.' : ''}"
      empty={ceilings.length ? undefined : "Aucun compte plafonné (Livret A, LDDS, LEP, PEA…) pour l'instant."}
    >
      <ul class="meters">
        {#each ceilings as c (c.account_id)}
          {@const full = c.fill_ratio >= 1}
          <li>
            <div class="meter-head">
              <span class="meter-name">{c.label}</span>
              <span class="meter-pct">{pct0.format(c.fill_ratio)}</span>
            </div>
            <div
              class="meter"
              role="meter"
              aria-label="{c.label} : rempli à {pct0.format(c.fill_ratio)}"
              aria-valuemin={0}
              aria-valuemax={c.ceiling_cents / 100}
              aria-valuenow={Math.min(c.balance_cents, c.ceiling_cents) / 100}
              aria-valuetext="{formatCents(c.balance_cents)} sur {formatEurosWhole(c.ceiling_cents)}"
            >
              <span class="fill" class:full style:width="{Math.min(100, Math.max(0, c.fill_ratio * 100))}%"></span>
            </div>
            <p class="meter-foot">
              <span><Money cents={c.balance_cents} /> sur {formatEurosWhole(c.ceiling_cents)}</span>
              <span class="meter-room">
                {#if full}<Icon name="check" size={14} />Plafond atteint{:else}reste {formatEurosWhole(c.remaining_cents)}{/if}
              </span>
            </p>
          </li>
        {/each}
      </ul>
      {#snippet table()}
        <table>
          <caption class="sr-only">Remplissage des comptes plafonnés</caption>
          <thead><tr><th scope="col">Compte</th><th scope="col" class="num">Solde</th><th scope="col" class="num">Plafond</th><th scope="col" class="num">Reste</th><th scope="col" class="num">Rempli</th></tr></thead>
          <tbody>
            {#each ceilings as c (c.account_id)}
              <tr><th scope="row">{c.label}</th><td class="num">{formatCents(c.balance_cents)}</td><td class="num">{formatCents(c.ceiling_cents)}</td><td class="num">{formatCents(c.remaining_cents)}</td><td class="num">{pct0.format(c.fill_ratio)}</td></tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </ChartCard>
  </div>
{/if}

<style>
  .gains {
    width: 100%;
    margin-top: var(--space-4);
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .gains th,
  .gains td {
    padding: var(--space-2) var(--space-3);
    border-top: 1px solid var(--color-border);
    text-align: left;
    font-weight: var(--weight-regular);
  }
  .gains thead th {
    border-top: 0;
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .gains tbody th,
  .gains tfoot th {
    font-weight: var(--weight-medium);
  }
  .gains tfoot > tr > * {
    font-weight: var(--weight-semibold);
  }
  .gains .num {
    text-align: right;
  }
  .gains .muted {
    color: var(--color-ink-muted);
  }
  .page {
    display: grid;
    gap: var(--space-6);
    transition: opacity 200ms var(--ease-out);
  }
  .page.loading {
    opacity: 0.6;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-5);
  }
  .filter {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .filter-label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .hero-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-1) var(--space-4);
    width: 100%;
  }
  .seg {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-sm);
    background: var(--color-surface);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: 30px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--color-ink-secondary);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
    transition: background-color 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .seg.small button {
    height: 26px;
  }
  .seg button:hover {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  .seg button[aria-checked="true"] {
    background: var(--color-ink);
    color: var(--color-surface);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
  }

  .kpis {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
  }
  .tile {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-5);
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    min-width: 0;
  }
  .tile :global(.spark) {
    margin-top: auto;
    padding-top: var(--space-2);
  }
  .hero {
    grid-row: span 2;
    padding: var(--space-5) var(--space-6);
    gap: var(--space-3);
  }
  .hero-foot {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    flex-wrap: wrap;
  }
  .hero-foot :global(.spark) {
    margin: 0;
    padding: 0;
  }
  .label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .value {
    line-height: var(--leading-tight);
  }
  .big {
    font-size: var(--text-2xl);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-display);
  }
  .muted {
    color: var(--color-ink-muted);
  }
  .forecast {
    color: var(--color-ink-muted);
  }
  .value.muted {
    font-size: var(--text-2xl);
  }
  .note {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .parts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-6);
    margin: auto 0 0;
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-border);
    width: 100%;
  }
  dt {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  dd {
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--weight-medium);
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
    gap: var(--space-6);
  }

  .picked {
    margin-top: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-surface-sunken);
  }
  .picked-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .picked h3 {
    font-size: var(--text-md);
  }
  .picked ul {
    list-style: none;
    margin: var(--space-2) 0 0;
    padding: 0;
  }
  .picked li {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-1) 0;
    font-size: var(--text-sm);
  }
  .icon-btn {
    display: inline-grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-ink-muted);
    cursor: pointer;
  }
  .icon-btn:hover {
    background: var(--color-surface);
    color: var(--color-ink);
  }
  .cell-btn {
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-accent);
    text-decoration: underline;
    text-underline-offset: 0.2em;
    text-decoration-thickness: 1px;
    cursor: pointer;
  }
  .depth-0 th {
    font-weight: var(--weight-semibold);
  }
  .depth-2 th,
  .depth-2 td {
    color: var(--color-ink-muted);
  }

  .meters {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: var(--space-5) var(--space-8);
  }
  .meter-head,
  .meter-foot {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-3);
  }
  .meter-name {
    font-weight: var(--weight-medium);
  }
  .meter-pct {
    font-weight: var(--weight-semibold);
  }
  .meter {
    height: 8px;
    margin: var(--space-2) 0;
    border-radius: var(--radius-full);
    background: var(--chart-seq-1);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: var(--radius-full);
    background: var(--chart-seq-5);
    transform-origin: left;
    animation: grow 600ms var(--ease-out) both;
  }
  .fill.full {
    background: var(--chart-seq-7);
  }
  .meter-foot {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .meter-room {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  @keyframes grow {
    from {
      transform: scaleX(0);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .fill {
      animation: none;
    }
    .page {
      transition: none;
    }
  }
  .error {
    color: var(--color-danger);
  }
  @media (max-width: 1023px) {
    .kpis {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .hero {
      grid-column: 1 / -1;
      grid-row: auto;
    }
  }
</style>
