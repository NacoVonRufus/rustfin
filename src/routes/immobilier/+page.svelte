<script lang="ts">
  import { onMount, tick } from "svelte";
  import Card from "$lib/components/Card.svelte";
  import Chart from "$lib/components/Chart.svelte";
  import ChartCard from "$lib/components/ChartCard.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import Button from "$lib/components/Button.svelte";
  import Field from "$lib/components/Field.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Money from "$lib/components/Money.svelte";
  import PropertyForm from "$lib/components/PropertyForm.svelte";
  import LoanForm from "$lib/components/LoanForm.svelte";
  import { api, type Loan, type Property, type PropertyEquity, type Schedule, type Valuation, type ValuationPoint } from "$lib/api";
  import { equityOption, loanCostOption, loanYearsOption, monthLong, portfolioOption } from "$lib/charts";
  import { amountError, formatCents, parseCents } from "$lib/money";
  import { isoToFr, parseMonthFr } from "$lib/dates";
  import { monthLabel, openMonthKey } from "$lib/nav";
  import {
    cagr, checkLoan, checkProperty, emptyLoan, emptyProperty, loanDraft, loanStats, loanYears, monthsBetween, propertyDraft, toLoan, toProperty,
    type LoanDraft, type LoanStats, type PropertyDraft,
  } from "$lib/realty";

  const month = openMonthKey();
  let properties = $state<Property[] | null>(null);
  let loans = $state<Loan[]>([]);
  let valuations: Valuation[] = [];
  let equities = $state<PropertyEquity[]>([]);
  let timelines = $state<Record<number, ValuationPoint[]>>({});
  let schedules = $state<Record<number, Schedule>>({});
  let forms = $state<Record<number, { month: string; value: string; error: string; saved: string }>>({});

  // One property or loan form open at a time, above the list.
  type Editor = { kind: "property"; draft: PropertyDraft } | { kind: "loan"; draft: LoanDraft };
  let editor = $state<Editor | null>(null);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let formError = $state("");
  let status = $state("");
  /** "property-3" / "loan-5" while its delete button waits for a second click. */
  let confirming = $state<string | null>(null);
  let editorEl = $state<HTMLElement>();

  onMount(async () => {
    await load();
    await tick();
    // Bring the current instalment into view inside each table, without scrolling the page.
    for (const el of document.querySelectorAll<HTMLElement>(".schedule")) {
      const row = el.querySelector<HTMLElement>("tr.current");
      if (row) el.scrollTop = row.offsetTop - el.clientHeight / 2;
    }
  });

  async function load() {
    let ps: Property[];
    [ps, loans, valuations, equities] = await Promise.all([api.listProperties(), api.listLoans(), api.listValuations(), api.propertyEquitySeries()]);
    for (const p of ps) {
      forms[p.id!] ??= { month: isoToFr(month), value: "", error: "", saved: "" };
      timelines[p.id!] = await api.valuationTimeline(p.id!, month, 12);
    }
    for (const l of loans) schedules[l.id!] = await api.amortizationSchedule(l.id!);
    properties = ps;
  }

  async function loadTimeline(id: number) {
    timelines[id] = await api.valuationTimeline(id, month, 12);
    equities = await api.propertyEquitySeries();
  }

  async function addValue(p: Property, e: SubmitEvent) {
    e.preventDefault();
    const f = forms[p.id!];
    const m = parseMonthFr(f.month);
    const v = parseCents(f.value);
    f.saved = "";
    if (!m) f.error = "Mois non reconnu. Exemple : 09/2026.";
    else if (m > month) f.error = `Le mois ne peut pas dépasser ${monthLabel(month)}.`;
    else if (v === null) f.error = amountError(f.value);
    else if (v < 0) f.error = "La valeur d'un bien ne peut pas être négative.";
    else f.error = "";
    if (f.error || !m || v === null) return;
    try {
      await api.saveValuation({ property_id: p.id!, month: m, value_cents: v });
      await loadTimeline(p.id!);
      f.value = "";
      f.saved = `${formatCents(v)} enregistré pour ${monthLabel(m)}.`;
    } catch (x) {
      f.error = String(x);
    }
  }

  async function removeValue(p: Property, m: string) {
    await api.deleteValuation(p.id!, m);
    await loadTimeline(p.id!);
    forms[p.id!].saved = `Valeur de ${monthLabel(m)} retirée : le mois est recalculé à partir des estimations voisines.`;
  }

  // ---------- add / edit / delete ----------
  async function open(e: Editor) {
    editor = e;
    errors = {};
    formError = "";
    status = "";
    confirming = null;
    await tick();
    editorEl?.scrollIntoView({ block: "start", behavior: "smooth" });
    editorEl?.querySelector<HTMLElement>("input")?.focus();
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!editor || busy) return;
    errors = editor.kind === "property" ? checkProperty(editor.draft) : checkLoan(editor.draft);
    if (Object.keys(errors).length) {
      await tick();
      editorEl?.querySelector<HTMLElement>("[aria-invalid='true']")?.focus();
      return;
    }
    busy = true;
    try {
      if (editor.kind === "property") {
        const d = editor.draft;
        const id = await api.saveProperty(toProperty(d));
        const v = parseCents(d.estimate);
        if (v === null) await api.deleteValuation(id, month);
        else await api.saveValuation({ property_id: id, month, value_cents: v });
        status = `« ${d.label.trim()} » enregistré.`;
      } else {
        await api.saveLoan(toLoan(editor.draft)!);
        status = `« ${editor.draft.label.trim()} » enregistré.`;
      }
      editor = null;
      await load();
    } catch (x) {
      formError = `L'enregistrement a échoué : ${x}`;
    }
    busy = false;
  }

  async function remove(kind: "property" | "loan", id: number, label: string) {
    const key = `${kind}-${id}`;
    if (confirming !== key) {
      confirming = key;
      return;
    }
    confirming = null;
    try {
      await api.deleteRow(kind, id);
      status =
        kind === "property" && loans.some((l) => l.property_id === id)
          ? `« ${label} » supprimé. Son prêt est conservé, sans bien rattaché.`
          : `« ${label} » supprimé.`;
      if (editor?.draft.id === id && editor.kind === kind) editor = null;
      await load();
    } catch (x) {
      status = `La suppression a échoué : ${x}`;
    }
  }

  // ---------- indicators ----------
  const stats = $derived(
    Object.fromEntries(loans.filter((l) => schedules[l.id!]).map((l) => [l.id!, loanStats(l, schedules[l.id!], month)])) as Record<number, LoanStats>,
  );
  const owedOn = (propertyId: number) =>
    loans.filter((l) => l.property_id === propertyId).reduce((s, l) => s + (stats[l.id!]?.outstanding ?? 0), 0);

  /** Today's figures of a property; value is the full market value, share the family's part of it. */
  function propertyNow(p: Property) {
    const value = timelines[p.id!]?.[0]?.value_cents ?? p.purchase_price_cents;
    const share = Math.round((value * p.share_pct) / 100);
    const owed = owedOn(p.id!);
    const gain = value - p.purchase_price_cents;
    return {
      value, share, owed, gain,
      gainRatio: p.purchase_price_cents ? gain / p.purchase_price_cents : null,
      growth: cagr(p.purchase_price_cents, value, monthsBetween(p.purchase_date, month)),
      equity: share - owed,
      ltv: share > 0 ? owed / share : null,
    };
  }

  const totals = $derived.by(() => {
    const ps = (properties ?? []).map(propertyNow);
    const value = ps.reduce((s, p) => s + p.share, 0);
    const owed = Object.values(stats).reduce((s, x) => s + x.outstanding, 0);
    const running = loans.filter((l) => stats[l.id!] && l.start_month <= month && stats[l.id!].paidCount < stats[l.id!].count);
    return {
      value, owed,
      equity: value - owed,
      ltv: value > 0 ? owed / value : null,
      monthly: running.reduce((s, l) => s + stats[l.id!].monthlyWithInsurance, 0),
      interestLeft: Object.values(stats).reduce((s, x) => s + x.interestLeft, 0),
      costLeft: Object.values(stats).reduce((s, x) => s + x.interestLeft + x.insuranceLeft, 0),
    };
  });

  const pctFmt = new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 1 });
  const pctSigned = new Intl.NumberFormat("fr-FR", { style: "percent", maximumFractionDigits: 1, signDisplay: "exceptZero" });
  const pct = (r: number) => pctFmt.format(r);
  const rate = (bp: number) => new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2 }).format(bp / 100);
  const growth = (bp: number) =>
    bp ? `${new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2, signDisplay: "always" }).format(bp / 100)} % par an` : "Stable (0 %)";
  const short = (m: string) => {
    const [y, mo] = m.split("-").map(Number);
    return new Intl.DateTimeFormat("fr-FR", { month: "short", year: "numeric" }).format(new Date(y, mo - 1, 1));
  };
  const duration = (n: number) => {
    const y = Math.floor(n / 12), m = n % 12;
    return [y ? `${y} an${y > 1 ? "s" : ""}` : "", m ? `${m} mois` : ""].filter(Boolean).join(" ") || "0 mois";
  };
  const propertyName = (id: number | null) => properties?.find((p) => p.id === id)?.label;
</script>

{#snippet toolbar()}
  <div class="toolbar">
    <Button variant="secondary" onclick={() => open({ kind: "property", draft: emptyProperty() })}><Icon name="plus" size={16} />Ajouter un bien</Button>
    <Button variant="secondary" onclick={() => open({ kind: "loan", draft: emptyLoan(properties?.length === 1 ? properties[0].id : null) })}>
      <Icon name="plus" size={16} />Ajouter un prêt
    </Button>
  </div>
{/snippet}

{#snippet editorCard()}
  {#if editor}
    <div bind:this={editorEl} class="editor-anchor">
      <Card title={editor.draft.id === null ? (editor.kind === "property" ? "Nouveau bien" : "Nouveau prêt") : `Modifier « ${editor.draft.label} »`}>
        <form onsubmit={save} novalidate>
          {#if editor.kind === "property"}
            <PropertyForm bind:value={editor.draft} {errors} />
          {:else}
            <LoanForm bind:value={editor.draft} {errors} properties={properties ?? []} />
          {/if}
          {#if formError}<p class="form-error" role="alert">{formError}</p>{/if}
          <div class="form-actions">
            <Button variant="ghost" onclick={() => (editor = null)} disabled={busy}>Annuler</Button>
            <Button type="submit" disabled={busy}>Enregistrer</Button>
          </div>
        </form>
      </Card>
    </div>
  {/if}
{/snippet}

<p class="sr-only" role="status">{status}</p>

{#if properties && !properties.length && !loans.length && !editor}
  <Card>
    <EmptyState icon="property" title="Aucun bien ni prêt"
      text="Ajoutez votre logement et son prêt pour suivre sa valeur, le capital restant dû et ce qui vous appartient déjà.">
      {#snippet action()}
        <Button onclick={() => open({ kind: "property", draft: emptyProperty() })}><Icon name="plus" size={16} />Ajouter un bien</Button>
      {/snippet}
    </EmptyState>
  </Card>
{:else if properties}
  <div class="page">
    {@render toolbar()}
    {#if status}<p class="status" aria-hidden="true">{status}</p>{/if}
    {@render editorCard()}

    <Card title="Vue d'ensemble">
      <dl class="kpis">
        <div><dt>Valeur (part de la famille)</dt><dd><Money cents={totals.value} size="lg" /></dd></div>
        <div><dt>Capital restant dû</dt><dd><Money cents={totals.owed} size="lg" /></dd></div>
        <div><dt>Part nette</dt><dd><Money cents={totals.equity} size="lg" /></dd></div>
        <div>
          <dt>Endettement <span class="sub">(dette ÷ valeur)</span></dt>
          <dd class="big">{totals.ltv === null ? "—" : pct(totals.ltv)}</dd>
        </div>
        <div><dt>Mensualités en cours</dt><dd><Money cents={totals.monthly} size="lg" /> <span class="sub">assurance comprise</span></dd></div>
        <div><dt>Reste à payer en intérêts et assurance</dt><dd><Money cents={totals.costLeft} size="lg" /></dd></div>
      </dl>
    </Card>

    {#if equities.filter((e) => e.points.length >= 2).length >= 2}
      {@const shown = equities.filter((e) => e.points.length >= 2)}
      <ChartCard
        title="Part nette de chaque bien"
        subtitle="Valeur de la part de la famille moins le capital restant dû, empilée bien par bien : le haut de la courbe est votre part nette immobilière totale. Après le mois en cours, c'est une projection."
      >
        <Chart height={340} label="Aires empilées : part nette de chaque bien dans le temps, puis projetée." option={(t) => portfolioOption(t, shown, month)} />
        {#snippet table()}
          <table>
            <caption class="sr-only">Part nette par bien et par mois</caption>
            <thead><tr><th scope="col">Mois</th>{#each shown as e (e.property_id)}<th scope="col" class="num">{e.label}</th>{/each}</tr></thead>
            <tbody>
              {#each [...new Set(shown.flatMap((e) => e.points.map((p) => p.month)))].sort() as m (m)}
                <tr>
                  <th scope="row">{monthLong(m)}</th>
                  {#each shown as e (e.property_id)}<td class="num">{formatCents(e.points.find((p) => p.month === m)?.equity_cents ?? 0)}</td>{/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {/snippet}
      </ChartCard>
    {/if}

    {#each properties as p (p.id)}
      {@const f = forms[p.id!]}
      {@const t = timelines[p.id!] ?? []}
      {@const now = propertyNow(p)}
      {@const eq = equities.find((e) => e.property_id === p.id)}
      {@const linked = loans.filter((l) => l.property_id === p.id)}
      <Card title={p.label}>
        {#snippet actions()}
          <Button variant="ghost" size="sm" onclick={() => open({ kind: "property", draft: propertyDraft(p, valuations, month) })}>Modifier</Button>
          <Button variant="ghost" size="sm" onclick={() => remove("property", p.id!, p.label)}>
            {confirming === `property-${p.id}` ? "Confirmer la suppression" : "Supprimer"}
          </Button>
        {/snippet}
        <dl class="kpis">
          <div><dt>Valeur en {monthLabel(month)}</dt><dd><Money cents={now.value} size="lg" /></dd></div>
          <div>
            <dt>Plus-value latente</dt>
            <dd class:up={now.gain > 0} class:down={now.gain < 0}>
              <Money cents={now.gain} size="lg" signed />
              {#if now.gainRatio !== null}<span class="sub">{pctSigned.format(now.gainRatio)}</span>{/if}
            </dd>
          </div>
          <div><dt>Évolution annuelle moyenne</dt><dd class="big">{now.growth === null ? "—" : pctSigned.format(now.growth)}</dd></div>
          <div><dt>Part nette</dt><dd><Money cents={now.equity} size="lg" />{#if now.share > 0}<span class="sub">{pct(now.equity / now.share)} de votre part</span>{/if}</dd></div>
          <div><dt>Endettement <span class="sub">(dette ÷ valeur)</span></dt><dd class="big">{now.ltv === null ? "—" : pct(now.ltv)}</dd></div>
        </dl>
        <dl class="facts">
          <div><dt>Prix d'achat</dt><dd><Money cents={p.purchase_price_cents} /></dd></div>
          <div><dt>Acheté le</dt><dd>{isoToFr(p.purchase_date)}</dd></div>
          <div><dt>Part détenue</dt><dd>{p.share_pct} %{#if p.share_pct < 100} · <Money cents={now.share} />{/if}</dd></div>
          <div><dt>Valorisation annuelle</dt><dd>{growth(p.annual_growth_bp)}</dd></div>
          <div><dt>{linked.length > 1 ? "Prêts" : "Prêt"}</dt><dd>{linked.length ? linked.map((l) => l.label).join(", ") : "Aucun"}</dd></div>
        </dl>

        <div class="valuation">
          <div>
            <h3>Valeur estimée, 12 derniers mois</h3>
            <p class="hint">Entre deux estimations, la valeur évolue en ligne droite ; après la dernière, elle suit la valorisation annuelle du bien.</p>
            <table class="timeline">
              <thead><tr><th scope="col">Mois</th><th scope="col" class="num">Valeur</th><th scope="col"><span class="sr-only">Origine</span></th></tr></thead>
              <tbody>
                {#each t as v (v.month)}
                  <tr class:carried={v.origin !== "estimee"}>
                    <th scope="row">{monthLabel(v.month)}</th>
                    <td class="num"><Money cents={v.value_cents} /></td>
                    <td class="origin">
                      {#if v.origin === "estimee"}
                        <span class="tag">estimée</span>
                        <button type="button" class="link" onclick={() => removeValue(p, v.month)} aria-label="Retirer la valeur de {monthLabel(v.month)}">Retirer</button>
                      {:else}
                        <span class="tag muted">{({ interpolee: "interpolée", projetee: "projetée", reportee: "reportée" })[v.origin]}</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if f}
            <form class="add" onsubmit={(e) => addValue(p, e)}>
              <h3>Ajouter une estimation</h3>
              <Field label="Mois" id="val-mois-{p.id}" hint="MM/AAAA">
                {#snippet children({ id, describedby })}
                  <input {id} aria-describedby={describedby} bind:value={f.month} autocomplete="off" />
                {/snippet}
              </Field>
              <Field label="Valeur du bien" id="val-montant-{p.id}" error={f.error}>
                {#snippet children({ id, describedby, invalid })}
                  <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={f.value}
                    inputmode="decimal" autocomplete="off" placeholder="330 000" />
                {/snippet}
              </Field>
              <Button type="submit" variant="secondary">Enregistrer la valeur</Button>
              <p class="saved" role="status">{f.saved}</p>
            </form>
          {/if}
        </div>
      </Card>

      {#if eq}
        <ChartCard
          title="« {p.label} » : valeur et capital restant dû"
          subtitle="Valeur de la part de la famille et capital restant dû ; la bande entre les deux est votre part nette. La zone grisée est une projection."
          empty={eq.points.length >= 2 ? undefined : "Pas encore assez de mois pour tracer une courbe."}
        >
          <Chart height={320} label="Courbes : valeur de « {p.label} » et capital restant dû, puis projetés ; la surface entre les deux est la part nette." option={(th) => equityOption(th, eq, month)} />
          {#snippet table()}
            <table>
              <caption class="sr-only">Valeur, capital restant dû et part nette de {p.label}</caption>
              <thead><tr><th scope="col">Mois</th><th scope="col" class="num">Valeur</th><th scope="col" class="num">Capital restant dû</th><th scope="col" class="num">Part nette</th></tr></thead>
              <tbody>
                {#each eq.points as pt (pt.month)}
                  <tr><th scope="row">{monthLong(pt.month)}{pt.projected ? " (projection)" : ""}</th><td class="num">{formatCents(pt.value_cents)}</td><td class="num">{formatCents(pt.outstanding_cents)}</td><td class="num">{formatCents(pt.equity_cents)}</td></tr>
                {/each}
              </tbody>
            </table>
          {/snippet}
        </ChartCard>
      {/if}
    {/each}

    {#each loans as l (l.id)}
      {@const s = schedules[l.id!]}
      {@const st = stats[l.id!]}
      <Card title={l.label}>
        {#snippet actions()}
          <Button variant="ghost" size="sm" onclick={() => open({ kind: "loan", draft: loanDraft(l) })}>Modifier</Button>
          <Button variant="ghost" size="sm" onclick={() => remove("loan", l.id!, l.label)}>
            {confirming === `loan-${l.id}` ? "Confirmer la suppression" : "Supprimer"}
          </Button>
        {/snippet}
        {#if st}
          <dl class="kpis">
            <div><dt>Capital restant dû</dt><dd><Money cents={st.outstanding} size="lg" /></dd></div>
            <div><dt>Mensualité</dt><dd><Money cents={st.monthlyWithInsurance} size="lg" /> <span class="sub">dont <Money cents={l.insurance_cents_per_month} /> d'assurance</span></dd></div>
            <div><dt>Intérêts restant à payer</dt><dd><Money cents={st.interestLeft} size="lg" /></dd></div>
            <div><dt>Coût total du crédit</dt><dd><Money cents={st.cost} size="lg" /> <span class="sub">{pct(st.cost / l.principal_cents)} du capital emprunté</span></dd></div>
          </dl>
          <div class="progress">
            <div class="progress-text">
              <span><strong>{pct(st.repaid)}</strong> du capital remboursé</span>
              <span class="sub">
                échéance {st.paidCount} sur {st.count} ·
                {st.paidCount >= st.count ? `terminé en ${monthLabel(st.end)}` : `fin en ${monthLabel(st.end)}, dans ${duration(st.count - st.paidCount)}`}
              </span>
            </div>
            <div class="bar" aria-hidden="true"><div style="width: {Math.min(100, st.repaid * 100)}%"></div></div>
          </div>
        {/if}
        <dl class="facts">
          <div><dt>Montant emprunté</dt><dd><Money cents={l.principal_cents} /></dd></div>
          <div><dt>Taux</dt><dd>{rate(l.annual_rate_bp)} %</dd></div>
          <div><dt>Durée</dt><dd>{duration(l.months)}</dd></div>
          {#if s}<div><dt>Mensualité hors assurance</dt><dd><Money cents={s.payment_cents} /></dd></div>{/if}
          {#if st}
            <div><dt>Intérêts déjà payés</dt><dd><Money cents={st.interestPaid} /></dd></div>
            <div><dt>Assurance sur toute la durée</dt><dd><Money cents={st.insuranceTotal} /></dd></div>
          {/if}
          <div><dt>Bien financé</dt><dd>{propertyName(l.property_id) ?? "Aucun"}</dd></div>
        </dl>
        {#if s}
          <h3 class="schedule-title">Tableau d'amortissement</h3>
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (a scrollable region must be reachable to scroll it by keyboard) -->
          <div class="schedule" tabindex="0" role="region" aria-label="Tableau d'amortissement de {l.label}">
            <table>
              <caption class="sr-only">Échéances de {l.label}, mensualités hors assurance. Le mois en cours est {monthLabel(month)}.</caption>
              <thead>
                <tr>
                  <th scope="col">Échéance</th><th scope="col" class="num">Mensualité</th><th scope="col" class="num">Intérêts</th>
                  <th scope="col" class="num">Capital</th><th scope="col" class="num">Restant dû</th>
                </tr>
              </thead>
              <tbody>
                {#each s.rows as r, i (r.month)}
                  <tr class:current={r.month === month} class:past={r.month < month} aria-current={r.month === month ? "date" : undefined}>
                    <th scope="row"><span class="n">{i + 1}</span>{short(r.month)}{#if r.month === month}<span class="now">ce mois</span>{/if}</th>
                    <td class="num"><Money cents={r.payment_cents} /></td>
                    <td class="num"><Money cents={r.interest_cents} /></td>
                    <td class="num"><Money cents={r.principal_cents} /></td>
                    <td class="num"><Money cents={r.outstanding_cents} /></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </Card>

      {#if s && st}
        {@const years = loanYears(l, s)}
        <div class="charts">
          <ChartCard
            title="Où va chaque année de remboursement"
            subtitle="Capital remboursé, intérêts{l.insurance_cents_per_month ? ' et assurance' : ''} par année civile. Les années passées sont estompées."
          >
            <Chart height={300} label="Barres empilées par année : capital remboursé, intérêts et assurance de « {l.label} »." option={(th) => loanYearsOption(th, years, month.slice(0, 4))} />
            {#snippet table()}
              <table>
                <caption class="sr-only">Capital, intérêts et assurance par année pour {l.label}</caption>
                <thead><tr><th scope="col">Année</th><th scope="col" class="num">Capital</th><th scope="col" class="num">Intérêts</th><th scope="col" class="num">Assurance</th></tr></thead>
                <tbody>
                  {#each years as y (y.year)}
                    <tr><th scope="row">{y.year}</th><td class="num">{formatCents(y.capital)}</td><td class="num">{formatCents(y.interest)}</td><td class="num">{formatCents(y.insurance)}</td></tr>
                  {/each}
                </tbody>
              </table>
            {/snippet}
          </ChartCard>
          <ChartCard
            title="Pour {formatCents(l.principal_cents)} empruntés, {formatCents(l.principal_cents + st.cost)} remboursés"
            subtitle="Répartition de tout ce que le prêt coûte, du premier au dernier mois."
          >
            <Chart height={300} label="Anneau : capital emprunté, intérêts et assurance de « {l.label} »." option={(th) => loanCostOption(th, l.principal_cents, st.interestPaid + st.interestLeft, st.insuranceTotal)} />
            {#snippet table()}
              <table>
                <caption class="sr-only">Coût total de {l.label}</caption>
                <tbody>
                  <tr><th scope="row">Capital emprunté</th><td class="num">{formatCents(l.principal_cents)}</td></tr>
                  <tr><th scope="row">Intérêts</th><td class="num">{formatCents(st.interestPaid + st.interestLeft)}</td></tr>
                  <tr><th scope="row">Assurance</th><td class="num">{formatCents(st.insuranceTotal)}</td></tr>
                </tbody>
              </table>
            {/snippet}
          </ChartCard>
        </div>
      {/if}
    {/each}
  </div>
{:else}
  {@render editorCard()}
{/if}

<style>
  .page {
    display: grid;
    gap: var(--space-6);
  }
  .toolbar,
  .form-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .form-actions {
    justify-content: flex-end;
    margin-top: var(--space-5);
  }
  .editor-anchor {
    scroll-margin-top: var(--space-6);
  }
  .form-error {
    margin-top: var(--space-4);
    color: var(--color-danger);
  }
  .status {
    font-size: var(--text-sm);
    color: var(--color-ink-secondary);
  }
  dl {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-10);
  }
  .kpis {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--space-5) var(--space-6);
  }
  .kpis + .facts,
  .progress + .facts {
    margin-top: var(--space-5);
    padding-top: var(--space-4);
    border-top: 1px solid var(--color-border);
  }
  .kpis dd {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-1) var(--space-2);
  }
  .big {
    font-size: var(--text-2xl);
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
  }
  .sub {
    font-size: var(--text-xs);
    font-weight: var(--weight-regular);
    color: var(--color-ink-muted);
  }
  .up .sub {
    color: var(--color-gain);
  }
  .down .sub {
    color: var(--color-loss);
  }
  .progress {
    display: grid;
    gap: var(--space-2);
    margin-top: var(--space-5);
  }
  .progress-text {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }
  .bar {
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--color-surface-sunken);
    overflow: hidden;
  }
  .bar > div {
    height: 100%;
    border-radius: inherit;
    background: var(--color-accent);
  }
  .charts {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
    gap: var(--space-6);
  }
  dt {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
  }
  dd {
    margin: 2px 0 0;
    font-weight: var(--weight-medium);
  }
  h3 {
    font-size: var(--text-md);
  }
  .hint {
    margin-top: 2px;
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .num {
    text-align: right;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  thead th {
    padding: var(--space-2) var(--space-3);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
    text-align: left;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-surface);
  }
  thead th.num {
    text-align: right;
  }
  tbody th,
  tbody td {
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--color-border);
    text-align: left;
    font-weight: var(--weight-regular);
  }
  tbody td.num {
    text-align: right;
  }
  tbody tr:last-child > * {
    border-bottom: 0;
  }

  /* ---------- valuations ---------- */
  .valuation {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(240px, 1fr);
    gap: var(--space-10);
    margin-top: var(--space-6);
    padding-top: var(--space-5);
    border-top: 1px solid var(--color-border);
  }
  .timeline {
    margin-top: var(--space-3);
  }
  .timeline tbody th {
    font-weight: var(--weight-medium);
  }
  .carried th,
  .carried td {
    color: var(--color-ink-muted);
  }
  .origin {
    width: 1%;
    white-space: nowrap;
  }
  .tag {
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-secondary);
  }
  .tag.muted {
    font-weight: var(--weight-regular);
    color: var(--color-ink-muted);
  }
  .link {
    margin-left: var(--space-3);
    padding: 0;
    border: 0;
    background: none;
    font-size: var(--text-xs);
    color: var(--color-accent);
    text-decoration: underline;
    text-underline-offset: 0.2em;
    cursor: pointer;
  }
  .add {
    display: grid;
    gap: var(--space-4);
    align-content: start;
    justify-items: start;
  }
  .add :global(.field) {
    width: 100%;
  }
  .amount {
    text-align: right;
  }
  .saved {
    font-size: var(--text-sm);
    color: var(--color-ink-secondary);
  }

  /* ---------- amortisation ---------- */
  .schedule-title {
    margin-top: var(--space-6);
  }
  .schedule {
    margin-top: var(--space-3);
    max-height: 420px;
    overflow-y: auto;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
  }
  .schedule thead th {
    position: sticky;
    top: 0;
    z-index: 1;
  }
  .schedule tr > :first-child {
    padding-left: var(--space-4);
  }
  .schedule tr > :last-child {
    padding-right: var(--space-4);
  }
  .n {
    display: inline-block;
    min-width: 3.5ch;
    margin-right: var(--space-2);
    color: var(--color-ink-muted);
    font-size: var(--text-xs);
  }
  .past > * {
    color: var(--color-ink-muted);
  }
  .current > * {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
    font-weight: var(--weight-semibold);
    border-block: 1px solid var(--color-border-strong);
  }
  .now {
    margin-left: var(--space-2);
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: var(--color-ink-secondary);
    color: var(--color-surface);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
  }
  @media (max-width: 1023px) {
    .charts {
      grid-template-columns: minmax(0, 1fr);
    }
    .valuation {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-6);
    }
  }
</style>
