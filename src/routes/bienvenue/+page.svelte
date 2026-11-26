<script lang="ts">
  import { onMount, tick } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import Button from "$lib/components/Button.svelte";
  import Field from "$lib/components/Field.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Money from "$lib/components/Money.svelte";
  import PresetGrid, { assetClasses } from "$lib/components/PresetGrid.svelte";
  import PropertyForm from "$lib/components/PropertyForm.svelte";
  import LoanForm from "$lib/components/LoanForm.svelte";
  import { checkLoan, checkProperty, emptyLoan, emptyProperty, loanDraft, loanFilled, propertyDraft, propertyFilled, toLoan, toProperty } from "$lib/realty";
  import { api, type Id, type Preset, type Summary, type Table } from "$lib/api";
  import { refreshFamily, setupStep } from "$lib/app.svelte";
  import { amountError, parseCents, centsToInput, formatEurosWhole } from "$lib/money";
  import { openMonth, openMonthKey, shiftMonth } from "$lib/nav";

  // ---------- steps ----------
  const steps = [
    { key: "bienvenue", label: "Bienvenue" },
    { key: "famille", label: "Votre famille" },
    { key: "comptes", label: "Vos comptes" },
    { key: "immobilier", label: "Immobilier & prêt" },
    { key: "fin", label: "C'est prêt" },
  ];
  const month = openMonthKey();
  const thisYear = new Date().getFullYear();

  let step = $state(0);
  let ready = $state(false);
  let busy = $state(false);
  let formError = $state("");
  let errors = $state<Record<string, string>>({});
  let heading = $state<HTMLHeadingElement>();

  // ---------- data being edited (mirrors the DB once saved; ids are DB ids) ----------
  type MemberRow = { id: Id; name: string; year: string; color: string };
  type SupportRow = { id: Id; label: string; assetClass: string; amount: string };
  type AccountRow = {
    uid: number;
    id: Id;
    kind: string;
    label: string | null; // null = automatic from type + owners
    openedOn: string;
    institution: string;
    owners: number[];
    holdingId: Id;
    amount: string;
    supports: SupportRow[];
  };

  // Categorical chart slots, so a member keeps the same colour in tomorrow's charts.
  const palette = ["#0571b0", "#e09c08", "#009e73", "#6a4ec7", "#d45e05", "#4eb0e6", "#c672a1", "#ada202"];

  let familyId: Id = $state(null);
  let familyName = $state("");
  let members = $state<MemberRow[]>([]);
  let presets = $state<Preset[]>([]);
  let accounts = $state<AccountRow[]>([]);
  // The wizard sets up one property and its loan; more are added on the Immobilier page.
  let property = $state(emptyProperty());
  let loan = $state(emptyLoan());
  let removed: { table: Table; id: number }[] = [];
  let summary = $state<Summary | null>(null);
  let uid = 0;

  const banks = [
    "BoursoBank", "Crédit Agricole", "BNP Paribas", "Société Générale", "LCL", "Caisse d'Épargne",
    "Banque Populaire", "La Banque Postale", "Crédit Mutuel", "CIC", "Fortuneo", "Hello bank!",
    "Revolut", "Trade Republic", "Linxea", "Amundi", "Natixis Interépargne",
  ];
  const classLabel = (k: string) => assetClasses.find((c) => c[0] === k)?.[1] ?? k;
  const preset = (kind: string) => presets.find((p) => p.kind === kind);
  const memberName = (id: number) => members.find((m) => m.id === id)?.name ?? "";
  const savedMembers = $derived(members.filter((m) => m.id !== null && m.name.trim()));

  function autoLabel(a: AccountRow): string {
    if (a.label) return a.label;
    const names = a.owners.map(memberName).filter(Boolean);
    const base = preset(a.kind)?.label ?? a.kind;
    return names.length ? `${base} ${names.join(" et ")}` : base;
  }

  // ---------- load: everything comes back from the DB, so a restart resumes where it stopped ----------
  onMount(async () => {
    try {
      const [family, ms, ps, accs, holdings, snaps, props, vals, loans] = await Promise.all([
        api.getFamily(), api.listMembers(), api.listPresets(), api.listAccounts(), api.listHoldings(),
        api.listSnapshots(), api.listProperties(), api.listValuations(), api.listLoans(),
      ]);
      presets = ps;
      familyId = family?.id ?? null;
      familyName = family?.name ?? "";
      members = ms.map((m) => ({ id: m.id, name: m.name, year: m.birth_year?.toString() ?? "", color: m.color }));
      if (!members.length) members = [newMember()];
      const balance = (hid: Id) => {
        const s = snaps.find((s) => s.holding_id === hid && s.month === month);
        return s ? centsToInput(s.balance_cents) : "";
      };
      accounts = accs.map((a) => {
        const [main, ...rest] = holdings.filter((h) => h.account_id === a.id);
        return {
          uid: uid++, id: a.id, kind: a.kind, label: a.label, openedOn: a.opened_on, institution: a.institution,
          owners: a.owners, holdingId: main?.id ?? null, amount: balance(main?.id ?? null),
          supports: rest.map((h) => ({ id: h.id, label: h.label, assetClass: h.asset_class, amount: balance(h.id) })),
        };
      });
      if (props[0]) property = propertyDraft(props[0], vals, month);
      // The first property's loan, else the first loan.
      const l = loans.find((l) => props[0] && l.property_id === props[0].id) ?? loans[0];
      if (l) loan = loanDraft(l);
      const asked = page.url.searchParams.get("etape") ?? setupStep.get();
      const i = steps.findIndex((s) => s.key === asked);
      step = i > 0 ? i : family ? 1 : 0;
      if (step === 4) await loadSummary();
    } catch (e) {
      formError = String(e);
    }
    ready = true;
    await tick();
    heading?.focus();
  });

  // ---------- navigation ----------
  async function go(i: number) {
    step = i;
    errors = {};
    formError = "";
    setupStep.set(i > 0 && i < steps.length - 1 ? steps[i].key : i === steps.length - 1 ? "fin" : null);
    if (i === 4) await loadSummary();
    await tick();
    heading?.focus();
  }

  async function next(e?: SubmitEvent) {
    e?.preventDefault();
    if (busy) return;
    busy = true;
    formError = "";
    try {
      const ok = [async () => true, saveFamily, saveAccounts, saveProperty, async () => true][step];
      if (await ok()) {
        if (step === 4) await finish();
        else await go(step + 1);
      } else {
        await tick();
        document.querySelector<HTMLElement>("[aria-invalid='true'], .chip.invalid")?.focus();
      }
    } catch (err) {
      formError = `L'enregistrement a échoué : ${err}`;
    } finally {
      busy = false;
    }
  }

  async function finish() {
    setupStep.set(null);
    await refreshFamily();
    await goto("/");
  }

  async function loadDemo() {
    busy = true;
    try {
      await api.loadDemo(shiftMonth(month, -1)); // the open month is left for « Saisie du mois »
      await finish();
    } catch (e) {
      formError = String(e);
    } finally {
      busy = false;
    }
  }

  async function quit() {
    setupStep.set(null);
    await refreshFamily();
    await goto("/");
  }

  async function loadSummary() {
    summary = await api.dashboardSummary(month);
  }

  // ---------- step 2: family ----------
  function newMember(): MemberRow {
    const used = new Set(members.map((m) => m.color));
    return { id: null, name: "", year: "", color: palette.find((c) => !used.has(c)) ?? palette[members.length % 8] };
  }

  async function addMember(focus = true) {
    members.push(newMember());
    if (focus) {
      await tick();
      document.getElementById(`membre-${members.length - 1}-nom`)?.focus();
    }
  }

  async function removeMember(i: number) {
    const [m] = members.splice(i, 1);
    if (m.id !== null) {
      removed.push({ table: "member", id: m.id });
      for (const a of accounts) a.owners = a.owners.filter((o) => o !== m.id);
    }
    if (!members.length) members.push(newMember());
    await tick();
    document.getElementById(`membre-${Math.min(i, members.length - 1)}-nom`)?.focus();
  }

  function memberKey(e: KeyboardEvent, i: number) {
    if (e.key !== "Enter" || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    const last = i === members.length - 1;
    if (!last) document.getElementById(`membre-${i + 1}-nom`)?.focus();
    else if (members[i].name.trim()) addMember();
    else (e.currentTarget as HTMLElement).closest("form")?.requestSubmit();
  }

  async function saveFamily(): Promise<boolean> {
    const err: Record<string, string> = {};
    if (!familyName.trim()) err["famille-nom"] = "Donnez un nom à la famille, par exemple « Famille Martin ».";
    const named = members.filter((m) => m.name.trim());
    if (!named.length) err["membre-0-nom"] = "Ajoutez au moins une personne.";
    members.forEach((m, i) => {
      const y = Number(m.year);
      if (m.year.trim() && !(Number.isInteger(y) && y >= 1900 && y <= thisYear))
        err[`membre-${i}-annee`] = `Année entre 1900 et ${thisYear}, ou laissez vide.`;
    });
    errors = err;
    if (Object.keys(err).length) return false;

    familyId = await api.saveFamily({ id: familyId, name: familyName.trim() });
    for (const m of members.filter((m) => !m.name.trim() && m.id !== null)) {
      removed.push({ table: "member", id: m.id! });
      for (const a of accounts) a.owners = a.owners.filter((o) => o !== m.id);
    }
    members = named;
    for (const m of members) {
      m.id = await api.saveMember({
        id: m.id, name: m.name.trim(), birth_year: m.year.trim() ? Number(m.year) : null, color: m.color,
      });
    }
    await flushDeletes("member");
    return true;
  }

  async function flushDeletes(...tables: Table[]) {
    for (const r of removed.filter((r) => tables.includes(r.table))) await api.deleteRow(r.table, r.id);
    removed = removed.filter((r) => !tables.includes(r.table));
  }

  // ---------- step 3: accounts ----------
  const added = (kind: string) => accounts.filter((a) => a.kind === kind).length;

  async function addAccount(p: Preset) {
    const owners = savedMembers.length ? [savedMembers[0].id!] : [];
    // Newest first: the new account lands at the top of the left column, beside the tile just clicked.
    accounts.unshift({
      uid: uid, id: null, kind: p.kind, label: null, openedOn: `${month}-01`, institution: "", owners,
      holdingId: null, amount: "", supports: [],
    });
    await tick();
    const row = document.getElementById(`compte-${uid++}`);
    row?.scrollIntoView({ block: "nearest" });
    row?.querySelector<HTMLElement>("button[aria-pressed], input")?.focus({ preventScroll: true });
  }

  async function removeAccount(i: number) {
    const [a] = accounts.splice(i, 1);
    if (a.id !== null) removed.push({ table: "account", id: a.id });
    await tick();
    document.getElementById(`tuile-${a.kind}`)?.focus();
  }

  function toggleOwner(a: AccountRow, id: number) {
    a.owners = a.owners.includes(id) ? a.owners.filter((o) => o !== id) : [...a.owners, id];
  }

  async function addSupport(a: AccountRow) {
    a.supports.push({ id: null, label: "", assetClass: "actions", amount: "" });
    await tick();
    document.getElementById(`compte-${a.uid}-support-${a.supports.length - 1}-nom`)?.focus();
  }

  function removeSupport(a: AccountRow, j: number) {
    const [s] = a.supports.splice(j, 1);
    if (s.id !== null) removed.push({ table: "holding", id: s.id });
  }

  /** Enter inside an account row goes back to the tile grid instead of submitting the step. */
  function rowKey(e: KeyboardEvent, a: AccountRow) {
    if (e.key !== "Enter" || e.ctrlKey || e.metaKey || (e.target as HTMLElement).tagName !== "INPUT") return;
    e.preventDefault();
    document.getElementById(`tuile-${a.kind}`)?.focus();
  }

  function checkAmount(text: string, id: string, err: Record<string, string>, min?: number) {
    if (!text.trim()) return;
    const c = parseCents(text);
    if (c === null) err[id] = amountError(text);
    else if (min !== undefined && c < min) err[id] = "Le montant doit être positif.";
  }

  async function saveBalance(holdingId: number, text: string) {
    const c = parseCents(text);
    if (c === null) await api.deleteSnapshot(holdingId, month);
    else await api.saveSnapshot({ holding_id: holdingId, month, balance_cents: c, units_milli: null, confirmed: true });
  }

  async function saveAccounts(): Promise<boolean> {
    const err: Record<string, string> = {};
    accounts.forEach((a) => {
      if (!a.owners.length) err[`compte-${a.uid}-titulaires`] = "Choisissez au moins un titulaire.";
      checkAmount(a.amount, `compte-${a.uid}-solde`, err);
      a.supports.forEach((s, j) => {
        checkAmount(s.amount, `compte-${a.uid}-support-${j}-solde`, err);
        if (!s.label.trim() && s.amount.trim()) err[`compte-${a.uid}-support-${j}-nom`] = "Nommez ce support.";
      });
    });
    errors = err;
    if (Object.keys(err).length) return false;

    await flushDeletes("account", "holding");
    for (const a of accounts) {
      const isNew = a.id === null;
      a.id = await api.saveAccount({
        id: a.id, kind: a.kind, label: autoLabel(a), institution: a.institution.trim(), opened_on: a.openedOn,
        closed_on: null, owners: a.owners,
      });
      if (isNew) a.label = autoLabel(a);
      if (a.holdingId === null) {
        a.holdingId = (await api.listHoldings()).find((h) => h.account_id === a.id)?.id ?? null;
      }
      if (a.holdingId !== null) await saveBalance(a.holdingId, a.amount);
      for (const s of a.supports) {
        if (!s.label.trim()) continue;
        s.id = await api.saveHolding({ id: s.id, account_id: a.id, label: s.label.trim(), asset_class: s.assetClass });
        await saveBalance(s.id, s.amount);
      }
      a.supports = a.supports.filter((s) => s.label.trim());
    }
    return true;
  }

  // ---------- step 4: property & loan ----------
  async function saveProperty(): Promise<boolean> {
    const hasProperty = propertyFilled(property);
    const hasLoan = loanFilled(loan);
    errors = { ...(hasProperty ? checkProperty(property) : {}), ...(hasLoan ? checkLoan(loan) : {}) };
    if (Object.keys(errors).length) return false;

    if (hasProperty) {
      property.id = await api.saveProperty(toProperty(property));
      const v = parseCents(property.estimate);
      if (v === null) await api.deleteValuation(property.id, month);
      else await api.saveValuation({ property_id: property.id, month, value_cents: v });
    } else if (property.id !== null) {
      await api.deleteRow("property", property.id);
      property.id = null;
    }
    const typed = toLoan(loan);
    if (hasLoan && typed) {
      loan.id = await api.saveLoan({ ...typed, property_id: property.id });
    } else if (!hasLoan && loan.id !== null) {
      await api.deleteRow("loan", loan.id);
      loan.id = null;
    }
    return true;
  }

  /** Rewrites a readable amount in the canonical form ("9300.5" → "9 300,50") when the field loses focus. */
  function tidy(e: FocusEvent) {
    const el = e.target as HTMLInputElement;
    if (!el.classList?.contains("amount")) return;
    const c = parseCents(el.value);
    if (c !== null) {
      el.value = centsToInput(c);
      el.dispatchEvent(new Event("input", { bubbles: true }));
    }
  }

  /** A field's error goes away as soon as it is edited; the next Continuer re-checks everything. */
  function clearError(e: Event) {
    const id = (e.target as HTMLElement).id;
    if (errors[id]) delete errors[id];
  }

  const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;
</script>

<svelte:head>
  <title>{steps[step].label} · RustFin</title>
</svelte:head>

<div class="setup">
  <header class="top">
    <span class="brand"><span class="logo" aria-hidden="true"><span>R<small>€</small></span></span>RustFin</span>
    <nav aria-label="Progression de la configuration">
      <ol class="progress">
        {#each steps as s, i (s.key)}
          <li class:done={i < step} class:current={i === step} aria-current={i === step ? "step" : undefined}>
            <span class="dot" aria-hidden="true">{#if i < step}<Icon name="check" size={12} />{/if}</span>
            <span class="step-label">{s.label}</span>
            {#if i < step}<span class="sr-only">(fait)</span>{/if}
          </li>
        {/each}
      </ol>
    </nav>
    {#if familyId !== null && step > 0}
      <Button variant="ghost" size="sm" onclick={quit}>Quitter la configuration</Button>
    {:else}
      <span class="local"><Icon name="lock" size={16} />Données locales</span>
    {/if}
  </header>

  {#if ready}
    <!-- Ctrl/Cmd + Entrée continues from any field, so a long accounts list needs no tabbing to the footer. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form class="body" class:wide={step === 2} onsubmit={next} onfocusout={tidy} oninput={clearError} novalidate
      onkeydown={(e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); e.stopPropagation(); e.currentTarget.requestSubmit(); } }}>
      <p class="sr-only" aria-live="polite">Étape {step + 1} sur {steps.length} : {steps[step].label}</p>

      {#if step === 0}
        <section class="intro">
          <h1 bind:this={heading} tabindex="-1">Le patrimoine de toute la famille, en un coup d'œil</h1>
          <p class="lead">
            Chaque mois, notez le solde de vos comptes, de votre épargne et de vos biens : RustFin en tire votre
            patrimoine net, ce qui a bougé et qui détient quoi.
          </p>
          <ul class="promises">
            <li><Icon name="lock" size={18} /><span><strong>Vos données restent sur cet ordinateur.</strong> Pas de compte à créer, rien n'est envoyé en ligne.</span></li>
            <li><Icon name="calendar" size={18} /><span>Environ 3 minutes pour commencer. Gardez vos applications bancaires ouvertes à côté.</span></li>
          </ul>
          <div class="intro-actions">
            <Button type="submit" disabled={busy}>Commencer <Icon name="arrowRight" size={16} /></Button>
            {#if familyId === null}
              <button type="button" class="link" onclick={loadDemo} disabled={busy}>Charger une famille d'exemple</button>
            {/if}
          </div>
          {#if familyId === null}
            <p class="note">Une famille fictive sur 18 mois, pour explorer l'application. Vous pourrez la supprimer dans Paramètres.</p>
          {/if}
        </section>
      {:else if step === 1}
        <h1 bind:this={heading} tabindex="-1">Votre famille</h1>
        <p class="lead">Les personnes dont vous suivez les comptes, enfants compris. Chacune reçoit une couleur pour les graphiques.</p>

        <div class="card">
          <div class="family-name">
            <Field label="Nom de la famille" id="famille-nom" error={errors["famille-nom"]}>
              {#snippet children({ id, describedby, invalid })}
                <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={familyName}
                  placeholder="Famille Martin" autocomplete="off" required />
              {/snippet}
            </Field>
          </div>

          <fieldset class="members">
            <legend>Membres</legend>
            <ul>
              {#each members as m, i (m)}
                <li class="member">
                  <span class="swatch" style:background={m.color} aria-hidden="true"></span>
                  <Field label="Prénom" id="membre-{i}-nom" error={errors[`membre-${i}-nom`]}>
                    {#snippet children({ id, describedby, invalid })}
                      <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={m.name}
                        onkeydown={(e) => memberKey(e, i)} autocomplete="off" />
                    {/snippet}
                  </Field>
                  <Field label="Année de naissance" id="membre-{i}-annee" hint="Facultatif" error={errors[`membre-${i}-annee`]}>
                    {#snippet children({ id, describedby, invalid })}
                      <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={m.year}
                        onkeydown={(e) => memberKey(e, i)} inputmode="numeric" maxlength="4" placeholder="1985" autocomplete="off" />
                    {/snippet}
                  </Field>
                  <button type="button" class="icon-btn" onclick={() => removeMember(i)}
                    aria-label="Retirer {m.name.trim() || 'cette personne'}" disabled={members.length === 1 && !m.name}>
                    <Icon name="close" size={16} />
                  </button>
                </li>
              {/each}
            </ul>
            <div class="row-actions">
              <Button variant="secondary" size="sm" onclick={() => addMember()}><Icon name="plus" size={16} />Ajouter une personne</Button>
              <span class="kbd-hint">Entrée dans un prénom ajoute la personne suivante.</span>
            </div>
          </fieldset>
        </div>
      {:else if step === 2}
        <h1 bind:this={heading} tabindex="-1">Vos comptes</h1>
        <p class="lead">Choisissez un type de compte à gauche, puis réglez-le à droite avec son solde d'aujourd'hui. Vous pourrez en ajouter d'autres plus tard.</p>

        <div class="workbench">
        <section class="presets" aria-label="Types de comptes">
          <PresetGrid {presets} count={added} onpick={addAccount} />
        </section>
        <section class="added" aria-labelledby="comptes-ajoutes">
          <h2 id="comptes-ajoutes">Comptes ajoutés <span class="muted">{accounts.length}</span></h2>
          {#if !accounts.length}
            <p class="none">Aucun compte pour l'instant. Choisissez un type à gauche pour l'ajouter ici.</p>
          {:else}
            <p class="kbd-hint">Entrée dans un champ revient à la liste des types de comptes.</p>
            <ul class="accounts">
              {#each accounts as a, i (a.uid)}
                {@const p = preset(a.kind)}
                <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                <li class="account card" id="compte-{a.uid}" onkeydown={(e) => rowKey(e, a)}>
                  <div class="account-head">
                    <h3>{autoLabel(a)}</h3>
                    {#if p?.ceiling_cents}<span class="muted small">Plafond {formatEurosWhole(p.ceiling_cents)}</span>{/if}
                    <button type="button" class="icon-btn" onclick={() => removeAccount(i)} aria-label="Retirer {autoLabel(a)}">
                      <Icon name="close" size={16} />
                    </button>
                  </div>
                  <div class="account-fields">
                    <fieldset class="owners" aria-describedby={errors[`compte-${a.uid}-titulaires`] ? `compte-${a.uid}-titulaires-error` : undefined}>
                      <legend>Titulaires</legend>
                      <div class="chips">
                        {#each savedMembers as m (m.id)}
                          <button type="button" class="chip" aria-pressed={a.owners.includes(m.id!)}
                            class:invalid={!!errors[`compte-${a.uid}-titulaires`]}
                            onclick={() => toggleOwner(a, m.id!)}>
                            <span class="swatch sm" style:background={m.color} aria-hidden="true"></span>{m.name}
                            {#if a.owners.includes(m.id!)}<Icon name="check" size={14} />{/if}
                          </button>
                        {/each}
                      </div>
                      {#if errors[`compte-${a.uid}-titulaires`]}<p class="error" id="compte-{a.uid}-titulaires-error">{errors[`compte-${a.uid}-titulaires`]}</p>{/if}
                    </fieldset>
                    <Field label="Établissement" id="compte-{a.uid}-banque">
                      {#snippet children({ id, describedby })}
                        <input {id} aria-describedby={describedby} bind:value={a.institution} list="banques" autocomplete="off" placeholder="BoursoBank" />
                      {/snippet}
                    </Field>
                    <Field label={a.supports.length ? `Solde ${classLabel(p?.default_asset_class ?? "").toLowerCase()}` : "Solde aujourd'hui"}
                      id="compte-{a.uid}-solde" error={errors[`compte-${a.uid}-solde`]}>
                      {#snippet children({ id, describedby, invalid })}
                        <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={a.amount}
                          inputmode="decimal" autocomplete="off" placeholder="0,00" />
                      {/snippet}
                    </Field>
                  </div>
                  {#if p?.multi_holding}
                    {#each a.supports as s, j (s)}
                      <div class="support">
                        <Field label="Support" id="compte-{a.uid}-support-{j}-nom" error={errors[`compte-${a.uid}-support-${j}-nom`]}>
                          {#snippet children({ id, describedby, invalid })}
                            <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={s.label} placeholder="UC Monde" autocomplete="off" />
                          {/snippet}
                        </Field>
                        <Field label="Classe d'actifs" id="compte-{a.uid}-support-{j}-classe">
                          {#snippet children({ id, describedby })}
                            <select {id} aria-describedby={describedby} bind:value={s.assetClass}>
                              {#each assetClasses as [k, l] (k)}<option value={k}>{l}</option>{/each}
                            </select>
                          {/snippet}
                        </Field>
                        <Field label="Solde" id="compte-{a.uid}-support-{j}-solde" error={errors[`compte-${a.uid}-support-${j}-solde`]}>
                          {#snippet children({ id, describedby, invalid })}
                            <input {id} class="amount" aria-describedby={describedby} aria-invalid={invalid} bind:value={s.amount}
                              inputmode="decimal" autocomplete="off" placeholder="0,00" />
                          {/snippet}
                        </Field>
                        <button type="button" class="icon-btn" onclick={() => removeSupport(a, j)} aria-label="Retirer le support {s.label}">
                          <Icon name="close" size={16} />
                        </button>
                      </div>
                    {/each}
                    <div class="row-actions">
                      <Button variant="ghost" size="sm" onclick={() => addSupport(a)}><Icon name="plus" size={16} />Ajouter un support</Button>
                      {#if !a.supports.length}<span class="kbd-hint">Facultatif : un fonds euros, une UC… sinon un solde global suffit.</span>{/if}
                    </div>
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}
          <datalist id="banques">
            {#each banks as b (b)}<option value={b}></option>{/each}
          </datalist>
        </section>
        </div>
      {:else if step === 3}
        <h1 bind:this={heading} tabindex="-1">Immobilier & prêt</h1>
        <p class="lead">Votre logement et son prêt, si vous en avez. Sinon, passez cette étape.</p>

        <div class="two">
          <div class="card"><PropertyForm bind:value={property} {errors} /></div>
          <div class="card"><LoanForm bind:value={loan} {errors} /></div>
        </div>
      {:else}
        <section class="finale">
          <h1 bind:this={heading} tabindex="-1">C'est prêt</h1>
          {#if summary?.net_worth}
            <p class="lead">Patrimoine net de {familyName} en {openMonth()} :</p>
            <Money cents={summary.net_worth.net_cents} size="hero" />
            <dl class="split">
              <div><dt>Placements</dt><dd><Money cents={summary.net_worth.financial_cents} /></dd></div>
              <div><dt>Immobilier</dt><dd><Money cents={summary.net_worth.property_cents} /></dd></div>
              <div><dt>Dette restante</dt><dd><Money cents={-summary.net_worth.debt_cents} /></dd></div>
            </dl>
          {:else}
            <p class="lead">La famille est enregistrée. Ajoutez le solde d'un compte pour voir votre patrimoine.</p>
          {/if}
          <p class="recap">
            {plural(summary?.member_count ?? 0, "personne", "personnes")} ·
            {plural(summary?.account_count ?? 0, "compte", "comptes")} ·
            {plural(summary?.property_count ?? 0, "bien", "biens")} ·
            {plural(summary?.loan_count ?? 0, "prêt", "prêts")}
            <span class="muted">— soldes enregistrés pour {openMonth()}</span>
          </p>
        </section>
      {/if}

      {#if formError}<p class="form-error" role="alert">{formError}</p>{/if}

      {#if step > 0}
        <footer class="actions">
          <Button variant="ghost" onclick={() => go(step - 1)} disabled={busy}><Icon name="arrowLeft" size={16} />Retour</Button>
          <span class="spacer"></span>
          <span class="kbd-hint shortcut">Ctrl + Entrée pour continuer</span>
          {#if step === 2 || step === 3}
            <Button variant="ghost" onclick={() => go(step + 1)} disabled={busy}>Passer cette étape</Button>
          {/if}
          <Button type="submit" disabled={busy}>
            {step === 4 ? "Voir le tableau de bord" : "Continuer"}
            <Icon name="arrowRight" size={16} />
          </Button>
        </footer>
      {/if}
    </form>
  {/if}
</div>

<style>
  .setup {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
  }

  /* ---------- header + progress ---------- */
  .top {
    position: sticky;
    top: 0;
    z-index: 1;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: var(--space-6);
    height: var(--header-height);
    padding: 0 var(--space-8);
    background: color-mix(in srgb, var(--color-bg) 92%, transparent);
    backdrop-filter: saturate(1.4) blur(8px);
    border-bottom: 1px solid var(--color-border);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-weight: var(--weight-semibold);
    font-size: var(--text-lg);
    letter-spacing: -0.01em;
  }
  .logo {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: var(--radius-md);
    background: var(--color-accent-solid);
    color: var(--color-on-accent);
    font-size: var(--text-sm);
    letter-spacing: -0.02em;
  }
  /* « centimes en retrait » in the mark: the € tail sits smaller and quieter, like on every amount */
  .logo small {
    margin-left: 1px;
    font-size: 0.7em;
    opacity: 0.75;
  }
  .local {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .top > :global(:last-child) {
    justify-self: end;
  }
  .progress {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .progress li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
    white-space: nowrap;
  }
  .progress li + li::before {
    content: "";
    width: 20px;
    height: 1px;
    margin-right: var(--space-1);
    background: var(--color-border-strong);
  }
  .dot {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: var(--radius-full);
    border: 1.5px solid var(--color-border-strong);
    background: var(--color-surface);
  }
  .done .dot {
    border-color: var(--color-ink-secondary);
    background: var(--color-ink-secondary);
    color: var(--color-surface);
  }
  .current {
    color: var(--color-ink);
    font-weight: var(--weight-medium);
  }
  .current .dot {
    border: 5px solid var(--color-accent-solid);
  }

  /* ---------- body ---------- */
  .body {
    width: 100%;
    max-width: 760px;
    margin: 0 auto;
    padding: var(--space-10) var(--space-8) 0;
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .body.wide {
    max-width: 1240px;
  }
  h1 {
    font-size: var(--text-3xl);
    letter-spacing: var(--tracking-display);
    line-height: var(--leading-tight);
    outline: none;
  }
  .lead {
    margin-top: var(--space-2);
    max-width: 62ch;
    font-size: var(--text-lg);
    color: var(--color-ink-secondary);
  }
  h2 {
    font-size: var(--text-sm);
    font-weight: var(--weight-semibold);
    color: var(--color-ink-secondary);
  }
  .muted {
    color: var(--color-ink-muted);
    font-weight: var(--weight-regular);
  }
  .small,
  .kbd-hint,
  .note {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .card {
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
    padding: var(--space-5) var(--space-6);
  }
  .body > .card,
  .two {
    margin-top: var(--space-8);
  }
  fieldset {
    margin: 0;
    min-width: 0;
    border: 0;
    padding: 0;
  }
  legend {
    padding: 0;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-secondary);
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: var(--control-height);
    height: var(--control-height);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--color-ink-muted);
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out);
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .row-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-top: var(--space-3);
  }
  .swatch {
    width: 12px;
    height: 12px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
  }
  .swatch.sm {
    width: 8px;
    height: 8px;
  }
  .amount {
    text-align: right;
  }

  /* ---------- welcome ---------- */
  .intro {
    margin-block: auto;
    padding-bottom: var(--space-16);
  }
  .intro h1 {
    max-width: 18ch;
    font-size: var(--text-4xl);
  }
  .intro .lead {
    margin-top: var(--space-4);
  }
  .promises {
    list-style: none;
    margin: var(--space-8) 0 0;
    padding: 0;
    display: grid;
    gap: var(--space-3);
    color: var(--color-ink-secondary);
  }
  .promises li {
    display: flex;
    gap: var(--space-3);
    align-items: flex-start;
  }
  .promises :global(svg) {
    margin-top: 1px;
    color: var(--color-ink-muted);
  }
  .promises strong {
    color: var(--color-ink);
    font-weight: var(--weight-semibold);
  }
  .intro-actions {
    display: flex;
    align-items: center;
    gap: var(--space-6);
    margin-top: var(--space-10);
  }
  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--color-accent);
    font-weight: var(--weight-medium);
    text-decoration: underline;
    text-underline-offset: 0.2em;
    text-decoration-thickness: 1px;
    cursor: pointer;
  }
  .note {
    margin-top: var(--space-3);
  }

  /* ---------- family ---------- */
  .family-name {
    max-width: 360px;
  }
  .members {
    margin-top: var(--space-6);
    padding-top: var(--space-5);
    border-top: 1px solid var(--color-border);
  }
  .members ul {
    list-style: none;
    margin: var(--space-3) 0 0;
    padding: 0;
    display: grid;
    gap: var(--space-3);
  }
  .member {
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr) 180px var(--control-height);
    gap: var(--space-3);
    align-items: start;
  }
  .member .swatch {
    margin-top: 32px;
  }
  .member .icon-btn {
    margin-top: 22px;
  }

  /* ---------- accounts: type picker left, settings right ---------- */
  .workbench {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-8);
    align-items: start;
    margin-top: var(--space-8);
  }
  /* The picker stays in view while the account list grows. */
  .presets {
    position: sticky;
    top: calc(var(--header-height) + var(--space-4));
    max-height: calc(100vh - var(--header-height) - var(--space-4) - 104px);
    overflow-y: auto;
    padding: var(--space-4);
    background: var(--color-surface-sunken);
    border-radius: var(--radius-lg);
    scrollbar-width: thin;
  }
  .added h2 {
    font-size: var(--text-lg);
    color: var(--color-ink);
  }
  .none {
    margin-top: var(--space-2);
    color: var(--color-ink-muted);
  }
  .added .kbd-hint {
    margin-top: var(--space-1);
  }
  .accounts {
    list-style: none;
    margin: var(--space-4) 0 0;
    padding: 0;
    display: grid;
    gap: var(--space-3);
  }
  .account {
    padding: var(--space-4) var(--space-5);
    scroll-margin: calc(var(--header-height) + var(--space-4)) 0 120px;
    transition: border-color var(--duration-fast) var(--ease-out);
  }
  .account:focus-within {
    border-color: var(--color-border-strong);
  }
  .account-head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: -6px -8px var(--space-3) 0;
  }
  .account-head h3 {
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }
  .account-head .icon-btn {
    margin-left: auto;
  }
  .account-fields {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 160px;
    gap: var(--space-4);
    align-items: start;
  }
  .owners {
    grid-column: 1 / -1;
  }
  .owners legend {
    margin-bottom: var(--space-1);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--control-height);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-full);
    background: var(--color-surface);
    color: var(--color-ink-secondary);
    font-weight: var(--weight-medium);
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out), border-color var(--duration-fast) var(--ease-out);
  }
  .chip:hover {
    background: var(--color-surface-sunken);
  }
  .chip[aria-pressed="true"] {
    border-color: var(--color-ink-secondary);
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  .chip.invalid {
    border-color: var(--color-danger);
  }
  .error {
    margin-top: var(--space-1);
    font-size: var(--text-xs);
    color: var(--color-danger);
  }
  .support {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr) 160px var(--control-height);
    gap: var(--space-4);
    align-items: start;
    margin-top: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px dashed var(--color-border);
  }
  .support .icon-btn {
    margin-top: 22px;
    margin-left: calc(-1 * var(--space-2));
  }
  .account .row-actions {
    margin-top: var(--space-2);
    margin-left: calc(-1 * var(--space-3));
  }

  /* ---------- property ---------- */
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
    align-items: start;
  }
  /* ---------- last step ---------- */
  .finale {
    margin-block: auto;
    display: grid;
    justify-items: start;
    gap: var(--space-2);
    padding-bottom: var(--space-8);
  }
  .finale .lead {
    margin-top: var(--space-4);
  }
  .split {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin: var(--space-4) 0 0;
  }
  .split dt {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
  }
  .split dd {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-semibold);
  }
  .recap {
    margin-top: var(--space-6);
    color: var(--color-ink-secondary);
  }

  /* ---------- footer ---------- */
  .form-error {
    margin-top: var(--space-6);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-danger);
    border-radius: var(--radius-md);
    color: var(--color-danger);
  }
  .actions {
    position: sticky;
    bottom: 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-10);
    padding: var(--space-4) 0 var(--space-6);
    background: var(--color-bg);
    border-top: 1px solid var(--color-border);
  }
  .spacer {
    flex: 1;
  }
  .shortcut {
    margin-right: var(--space-2);
  }

  @media (max-width: 1023px) {
    .top {
      grid-template-columns: auto 1fr auto;
      padding: 0 var(--space-6);
    }
    .step-label {
      display: none;
    }
    .current .step-label {
      display: inline;
    }
    .body {
      padding-inline: var(--space-6);
    }
    .two {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 899px) {
    .workbench {
      grid-template-columns: minmax(0, 1fr);
    }
    .presets {
      position: static;
      max-height: none;
    }
  }
</style>
