<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { beforeNavigate, goto } from "$app/navigation";
  import { page } from "$app/state";
  import Card from "$lib/components/Card.svelte";
  import Button from "$lib/components/Button.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import Field from "$lib/components/Field.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Money from "$lib/components/Money.svelte";
  import Delta from "$lib/components/Delta.svelte";
  import { api, type EntryRow, type Member } from "$lib/api";
  import { amountError, centsToInput, formatPercent, parseCents } from "$lib/money";
  import { entryWarnings, ownerGroups } from "$lib/entry";
  import { monthLabel, openMonthKey, shiftMonth } from "$lib/nav";
  import { app } from "$lib/app.svelte";

  // The monthly ritual: one row per holding, last month beside this month, keyboard first.
  // Every cell autosaves (debounced while typing, at once on Enter/Tab/blur) through one ordered queue.

  const finished = openMonthKey(); // last finished month: the one to enter by default
  const latest = shiftMonth(finished, 1); // current month, provisional: nothing later can be entered
  const asked = page.url.searchParams.get("mois");
  let month = $state(asked && /^\d{4}-\d{2}$/.test(asked) && asked <= latest ? asked : finished);
  const prevMonth = $derived(shiftMonth(month, -1));

  let rows = $state<EntryRow[] | null>(null);
  let members = $state<Member[]>([]);
  let texts = $state<Record<number, string>>({});
  let errors = $state<Record<number, string>>({});
  // « Total versé » cells of investment accounts, by account id.
  let depTexts = $state<Record<number, string>>({});
  let depErrors = $state<Record<number, string>>({});
  // The month's free-text note; `noteSaved` is what the backend holds.
  let noteText = $state("");
  let noteSaved = "";
  let collapsed = $state<Record<string, boolean>>({});
  let saving = $state(0);
  let status = $state<"" | "saved" | "error">("");
  let message = $state("");
  let loadError = $state("");

  let queue: Promise<unknown> = Promise.resolve();
  const timers = new Map<number, ReturnType<typeof setTimeout>>();
  const before = new Map<number, { text: string; cents: number | null; confirmed: boolean }>();

  const groups = $derived(rows ? ownerGroups(rows, members) : []);
  const label = (m: string) => monthLabel(m).replace(/^./, (c) => c.toUpperCase());

  /** What the cell holds right now: the typed amount, or the saved one while the text is unreadable. */
  function current(r: EntryRow): number | null {
    const t = (texts[r.holding_id] ?? "").trim();
    if (!t) return null;
    return parseCents(t) ?? r.cents;
  }
  /** Value counted in totals: an empty cell keeps last month's balance, as everywhere else in the app. */
  const counted = (r: EntryRow) => current(r) ?? r.prev_cents ?? 0;
  const sum = (rs: EntryRow[], f: (r: EntryRow) => number) => rs.reduce((s, r) => s + f(r), 0);
  const accountRows = (id: number) => rows!.filter((r) => r.account_id === id);
  const isDone = (r: EntryRow) => r.cents !== null && r.confirmed && !errors[r.holding_id];
  const invalid = $derived(Object.keys(errors).length);
  const hasPrev = (rs: EntryRow[]) => rs.some((r) => r.prev_cents !== null);

  const total = $derived(rows ? sum(rows, counted) : 0);
  const prevTotal = $derived(rows ? sum(rows, (r) => r.prev_cents ?? 0) : 0);
  const pendingAccounts = $derived(rows ? new Set(rows.filter((r) => !isDone(r)).map((r) => r.account_id)).size : 0);
  const accountCount = $derived(rows ? new Set(rows.map((r) => r.account_id)).size : 0);
  // The sidebar's « à saisir » dot follows the last finished month.
  $effect(() => {
    if (rows && month === finished) app.pending = pendingAccounts;
  });
  const copyable = $derived(rows ? rows.filter((r) => r.cents === null && r.prev_cents !== null && !(texts[r.holding_id] ?? "").trim()).length : 0);

  async function load(focusFirst: boolean) {
    try {
      const [rs, ms, ns] = await Promise.all([api.entryGrid(month), api.listMembers(), api.listNotes()]);
      members = ms;
      noteSaved = ns.find((n) => n.month === month)?.text ?? "";
      noteText = noteSaved;
      for (const r of rs) {
        // Keep an unreadable typed text on screen: it was never saved, and must not vanish.
        if (!errors[r.holding_id]) texts[r.holding_id] = r.cents === null ? "" : centsToInput(r.cents);
        if (r.tracks_deposits && !depErrors[r.account_id])
          depTexts[r.account_id] = r.deposits_cents === null ? "" : centsToInput(r.deposits_cents);
      }
      rows = rs;
      loadError = "";
    } catch (e) {
      loadError = String(e);
      return;
    }
    if (!focusFirst) return;
    await tick();
    const cells = [...document.querySelectorAll<HTMLInputElement>("input[data-cell]")];
    (cells.find((c) => c.dataset.done !== "true") ?? cells[0])?.focus();
  }
  onMount(() => load(true));

  // ---------- saving ----------

  function persist(r: EntryRow, cents: number | null, confirmed: boolean) {
    confirmed = cents !== null && confirmed;
    if (r.cents === cents && r.confirmed === confirmed) return;
    const old = { cents: r.cents, confirmed: r.confirmed };
    r.cents = cents; // optimistic, so the next comparison sees what is queued
    r.confirmed = confirmed;
    const m = month;
    const id = r.holding_id;
    const run = () =>
      cents === null
        ? api.deleteSnapshot(id, m)
        : api.saveSnapshot({ holding_id: id, month: m, balance_cents: cents, units_milli: null, confirmed });
    // Idle queue: send now, so a save triggered while the window closes still leaves synchronously.
    const sent = saving === 0 ? run() : queue.then(run);
    saving++;
    queue = sent
      .then(() => {
        status = "saved";
        message = "";
      })
      .catch((e) => {
        if (r.cents === cents) Object.assign(r, old); // the next commit will retry
        status = "error";
        message = `Non enregistré : ${e}. La saisie reste affichée, réessayez.`;
      })
      .finally(() => saving--);
  }

  function commitNote() {
    const text = noteText.trim();
    if (text === noteSaved) return;
    const old = noteSaved;
    noteSaved = text;
    const m = month;
    const run = () => api.saveNote(m, text);
    const sent = saving === 0 ? run() : queue.then(run);
    saving++;
    queue = sent
      .then(() => {
        status = "saved";
        message = "";
      })
      .catch((e) => {
        if (noteSaved === text) noteSaved = old; // the next blur will retry
        status = "error";
        message = `Note non enregistrée : ${e}. Elle reste affichée, réessayez.`;
      })
      .finally(() => saving--);
  }

  /** « Total versé » shown for the account: typed, else entered, else carried from before. */
  function deposits(r: EntryRow): number | null {
    const t = (depTexts[r.account_id] ?? "").trim();
    return (t ? parseCents(t) : null) ?? r.deposits_cents ?? r.prev_deposits_cents;
  }

  /** Saves a « total versé » cell; empty deletes this month's entry, so the previous total carries on. */
  function commitDeposit(r: EntryRow): boolean {
    const id = r.account_id;
    const t = (depTexts[id] ?? "").trim();
    const cents = t ? parseCents(t) : null;
    if (t && cents === null) {
      depErrors[id] = amountError(t);
      return false;
    }
    delete depErrors[id];
    if (cents !== null) depTexts[id] = centsToInput(cents);
    if (cents === r.deposits_cents) return true;
    const ars = accountRows(id);
    const old = r.deposits_cents;
    for (const x of ars) x.deposits_cents = cents;
    const m = month;
    const run = () =>
      cents === null ? api.deleteDeposit(id, m) : api.saveDeposit({ account_id: id, month: m, total_cents: cents });
    const sent = saving === 0 ? run() : queue.then(run);
    saving++;
    queue = sent
      .then(() => {
        status = "saved";
        message = "";
      })
      .catch((e) => {
        for (const x of ars) if (x.deposits_cents === cents) x.deposits_cents = old;
        status = "error";
        message = `Non enregistré : ${e}. La saisie reste affichée, réessayez.`;
      })
      .finally(() => saving--);
    return true;
  }

  function depositKeydown(r: EntryRow, e: KeyboardEvent) {
    const input = e.currentTarget as HTMLInputElement;
    if (e.key === "Escape") {
      e.preventDefault();
      depTexts[r.account_id] = r.deposits_cents === null ? "" : centsToInput(r.deposits_cents);
      delete depErrors[r.account_id];
      requestAnimationFrame(() => input.select());
      return;
    }
    if (e.key !== "Enter" || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    if (!commitDeposit(r)) return;
    const cells = [...document.querySelectorAll<HTMLInputElement>("input[data-cell]")];
    cells[cells.indexOf(input) + (e.shiftKey ? -1 : 1)]?.focus();
  }

  /** Saves the cell. `confirm`: the user stepped through it (Enter/Tab), so a copied value counts as checked. */
  function commit(r: EntryRow, confirm: boolean, tidy: boolean): boolean {
    const id = r.holding_id;
    clearTimeout(timers.get(id));
    timers.delete(id);
    const t = (texts[id] ?? "").trim();
    if (!t) {
      delete errors[id];
      persist(r, null, false);
      return true;
    }
    const c = parseCents(t);
    if (c === null) {
      errors[id] = amountError(t);
      return false;
    }
    delete errors[id];
    persist(r, c, confirm || r.confirmed || c !== r.cents);
    if (tidy) texts[id] = centsToInput(c);
    return true;
  }

  function typed(r: EntryRow) {
    const id = r.holding_id;
    if (errors[id] && parseCents(texts[id] ?? "") !== null) delete errors[id];
    clearTimeout(timers.get(id));
    timers.set(id, setTimeout(() => commit(r, false, false), 500));
  }

  function flushAll() {
    for (const id of [...timers.keys()]) {
      const r = rows?.find((x) => x.holding_id === id);
      if (r) commit(r, false, false);
    }
    for (const r of rows ?? []) if (r.tracks_deposits) commitDeposit(r);
    if (rows) commitNote();
  }
  onDestroy(flushAll);

  // An unreadable amount is never saved: the first attempt to leave stops on it, the second leaves it behind.
  let leaveWarned = false;
  beforeNavigate((nav) => {
    if (Object.keys(depErrors).length && !leaveWarned && !nav.willUnload) {
      nav.cancel();
      leaveWarned = true;
      status = "error";
      message = "Total versé illisible, non enregistré. Corrigez-le ou appuyez sur Échap, puis quittez.";
      document.querySelector<HTMLInputElement>("input[id^='dep-'][aria-invalid='true']")?.focus();
      return;
    }
    if (!invalid || leaveWarned || nav.willUnload) return;
    nav.cancel();
    leaveWarned = true;
    status = "error";
    message = `${invalid} montant${invalid > 1 ? "s" : ""} illisible${invalid > 1 ? "s" : ""}, non enregistré${invalid > 1 ? "s" : ""}. Corrigez-le ou appuyez sur Échap, puis quittez.`;
    document.querySelector<HTMLInputElement>("input[data-cell][aria-invalid='true']")?.focus();
  });

  // ---------- keyboard ----------

  function focused(r: EntryRow, e: FocusEvent) {
    before.set(r.holding_id, { text: texts[r.holding_id] ?? "", cents: r.cents, confirmed: r.confirmed });
    (e.currentTarget as HTMLInputElement).select();
  }

  function keydown(r: EntryRow, e: KeyboardEvent) {
    const input = e.currentTarget as HTMLInputElement;
    if (e.key === "Escape") {
      const b = before.get(r.holding_id);
      if (!b) return;
      e.preventDefault();
      clearTimeout(timers.get(r.holding_id));
      timers.delete(r.holding_id);
      texts[r.holding_id] = b.text;
      delete errors[r.holding_id];
      persist(r, b.cents, b.confirmed);
      requestAnimationFrame(() => input.select());
      return;
    }
    if ((e.key !== "Enter" && e.key !== "Tab") || e.ctrlKey || e.metaKey || e.altKey) return;
    const cells = [...document.querySelectorAll<HTMLInputElement>("input[data-cell]")];
    const next = cells[cells.indexOf(input) + (e.shiftKey ? -1 : 1)];
    if (!commit(r, true, true)) {
      e.preventDefault(); // stay on the unreadable amount
      return;
    }
    before.set(r.holding_id, { text: texts[r.holding_id] ?? "", cents: r.cents, confirmed: r.confirmed });
    if (next) {
      e.preventDefault();
      next.focus();
    } else if (e.key === "Enter") {
      e.preventDefault();
      // Last cell: when the month is complete, Enter lands on the way to the dashboard.
      tick().then(() => document.getElementById("voir-tableau")?.focus());
    }
  }

  // ---------- actions ----------

  async function copyPrevious() {
    flushAll();
    await queue;
    try {
      const n = await api.copyPreviousMonth(month);
      await load(false);
      status = "saved";
      message = n ? `${n} solde${n > 1 ? "s" : ""} repris du mois précédent, à confirmer` : "Rien à reprendre";
      await tick();
      document.querySelector<HTMLInputElement>("input[data-cell][data-done='false']")?.focus();
    } catch (e) {
      status = "error";
      message = String(e);
    }
  }

  async function changeMonth(n: number) {
    flushAll();
    await queue;
    month = shiftMonth(month, n);
    texts = {};
    errors = {};
    depTexts = {};
    depErrors = {};
    status = "";
    message = "";
    await goto(`?mois=${month}`, { replaceState: true, keepFocus: true, noScroll: true });
    await load(false);
  }

  const toggle = (key: string) => (collapsed[key] = !collapsed[key]);
</script>

<svelte:window onbeforeunload={flushAll} />

{#if loadError}
  <p class="load-error" role="alert">Impossible de charger la saisie : {loadError}</p>
{:else if rows && !rows.length && month === finished && !members.length}
  <Card>
    <EmptyState icon="entry" title="Rien à saisir pour {monthLabel(month)}"
      text="Chaque mois, vous noterez ici le solde de fin de mois de chaque compte. Ajoutez d'abord les comptes de la famille.">
      {#snippet action()}
        <Button href="/comptes?ajouter"><Icon name="plus" size={16} />Ajouter des comptes</Button>
      {/snippet}
    </EmptyState>
  </Card>
{:else if rows}
  <div class="page">
    <div class="toolbar">
      <div class="picker" role="group" aria-label="Mois saisi">
        <button type="button" class="icon-btn" onclick={() => changeMonth(-1)} aria-label="Mois précédent, {monthLabel(prevMonth)}">
          <Icon name="chevronLeft" />
        </button>
        <h2 aria-live="polite">{label(month)}</h2>
        <button type="button" class="icon-btn" onclick={() => changeMonth(1)} disabled={month >= latest}
          aria-label="Mois suivant, {monthLabel(shiftMonth(month, 1))}">
          <Icon name="chevronRight" />
        </button>
      </div>
      <p class="sub">{month === latest ? "Mois en cours : soldes provisoires, à mettre à jour en fin de mois." : "Soldes de fin de mois, relevés dans vos applications bancaires."}</p>
      <!-- Only offered while something can be copied: a disabled primary on a finished month is noise. -->
      <div class="tool-actions">
        {#if copyable}
          <Button onclick={copyPrevious}>
            <Icon name="copy" size={16} />Reprendre le mois précédent
          </Button>
        {/if}
      </div>
    </div>

    {#if !rows.length}
      <Card>
        <EmptyState icon="entry" title="Aucun compte ouvert en {monthLabel(month)}"
          text="Les comptes clôturés avant ce mois sont masqués. Changez de mois ou ajoutez un compte.">
          {#snippet action()}
            <Button href="/comptes?ajouter" variant="secondary"><Icon name="plus" size={16} />Ajouter un compte</Button>
          {/snippet}
        </EmptyState>
      </Card>
    {:else}
      <Card padded={false}>
        <table class="grid">
          <caption class="sr-only">Soldes de {monthLabel(month)}, par titulaire et par compte</caption>
          <colgroup><col /><col class="c-prev" /><col class="c-cur" /><col class="c-delta" /></colgroup>
          <thead>
            <tr>
              <th scope="col">Compte</th>
              <th scope="col" class="num">Fin {monthLabel(prevMonth)}</th>
              <th scope="col" class="num">Fin {monthLabel(month)}</th>
              <th scope="col" class="num">Variation</th>
            </tr>
          </thead>
          {#each groups as g (g.key)}
            {@const open = !collapsed[g.key]}
            {@const gTotal = sum(g.items, counted)}
            {@const gPrev = sum(g.items, (r) => r.prev_cents ?? 0)}
            <tbody>
              <tr class="group">
                <th scope="rowgroup">
                  <button type="button" class="group-toggle" aria-expanded={open} onclick={() => toggle(g.key)}>
                    <span class="chev" class:shut={!open}><Icon name="chevronDown" size={16} /></span>
                    {#if g.color}<span class="swatch" style:background={g.color} aria-hidden="true"></span>{/if}
                    <span class="group-name">{g.label}</span>
                    <span class="group-count">{new Set(g.items.map((r) => r.account_id)).size} compte{new Set(g.items.map((r) => r.account_id)).size > 1 ? "s" : ""}</span>
                  </button>
                </th>
                <td class="num muted">{#if hasPrev(g.items)}<Money cents={gPrev} />{:else}—{/if}</td>
                <td class="num strong"><Money cents={gTotal} /></td>
                <td class="num">{#if hasPrev(g.items) && g.items.some((r) => current(r) !== null)}<Delta value={gTotal - gPrev} />{/if}</td>
              </tr>
              {#if open}
                {#each g.items as r, i (r.holding_id)}
                  {@const id = r.holding_id}
                  {@const cur = current(r)}
                  {@const warn = entryWarnings(r.prev_cents, cur, sum(accountRows(r.account_id), counted), r.ceiling_cents)}
                  {@const copied = r.cents !== null && !r.confirmed}
                  {#if r.holding_count > 1 && (i === 0 || g.items[i - 1].account_id !== r.account_id)}
                    {@const ar = accountRows(r.account_id)}
                    <tr class="account">
                      <th scope="row">{r.account_label}</th>
                      <td class="num muted"><Money cents={sum(ar, (x) => x.prev_cents ?? 0)} /></td>
                      <td class="num"><Money cents={sum(ar, counted)} /></td>
                      <td></td>
                    </tr>
                  {/if}
                  <tr class="row" class:nested={r.holding_count > 1}>
                    <th scope="row">
                      <label for="cell-{id}">{r.holding_count > 1 ? r.holding_label : r.account_label}</label>
                    </th>
                    <td class="num muted">{#if r.prev_cents !== null}<Money cents={r.prev_cents} />{:else}—{/if}</td>
                    <td class="num">
                      <div class="cell" class:copied class:done={isDone(r)} class:invalid={!!errors[id]} class:warned={warn.length > 0}>
                        <span class="mark" aria-hidden="true">
                          {#if isDone(r)}<Icon name="check" size={14} />{:else if copied}<Icon name="copy" size={14} />{/if}
                        </span>
                        <input id="cell-{id}" data-cell data-done={isDone(r)} inputmode="decimal" autocomplete="off" spellcheck="false"
                          bind:value={texts[id]} oninput={() => typed(r)} onfocus={(e) => focused(r, e)} onblur={() => commit(r, false, true)}
                          onkeydown={(e) => keydown(r, e)} aria-invalid={!!errors[id]}
                          aria-describedby="etat-{id}{warn.length || errors[id] ? ` note-{id}` : ''}" />
                        <span class="sr-only" id="etat-{id}">{isDone(r) ? "confirmé" : copied ? "repris du mois précédent, à confirmer" : "à saisir"}</span>
                      </div>
                    </td>
                    <td class="num delta">
                      {#if cur !== null && r.prev_cents !== null}
                        <span class="delta-line">
                          <Delta value={cur - r.prev_cents} />
                          {#if r.prev_cents !== 0}<span class="pct">{formatPercent((cur - r.prev_cents) / Math.abs(r.prev_cents))}</span>{/if}
                        </span>
                      {/if}
                      {#if errors[id] || warn.length}
                        <span class="note" class:error={!!errors[id]} id="note-{id}">
                          <Icon name="alert" size={14} />{errors[id] ?? warn.join(" ")}
                        </span>
                      {/if}
                    </td>
                  </tr>
                  {#if r.tracks_deposits && g.items[i + 1]?.account_id !== r.account_id}
                    {@const aid = r.account_id}
                    {@const dep = deposits(r)}
                    {@const gain = dep === null ? null : sum(accountRows(aid), counted) - dep}
                    <tr class="row nested deposit">
                      <th scope="row">
                        <label for="dep-{aid}">Total versé<span class="sr-only"> sur {r.account_label}</span></label>
                      </th>
                      <td class="num muted">{#if r.prev_deposits_cents !== null}<Money cents={r.prev_deposits_cents} />{:else}—{/if}</td>
                      <td class="num">
                        <div class="cell" class:invalid={!!depErrors[aid]}>
                          <span class="mark" aria-hidden="true"></span>
                          <input id="dep-{aid}" data-cell data-done="true" inputmode="decimal" autocomplete="off" spellcheck="false"
                            placeholder={r.prev_deposits_cents === null ? "Optionnel" : centsToInput(r.prev_deposits_cents)}
                            bind:value={depTexts[aid]} onfocus={(e) => (e.currentTarget as HTMLInputElement).select()}
                            onblur={() => commitDeposit(r)} onkeydown={(e) => depositKeydown(r, e)}
                            aria-invalid={!!depErrors[aid]} aria-describedby="dep-note-{aid}" />
                        </div>
                      </td>
                      <td class="num delta" id="dep-note-{aid}">
                        {#if depErrors[aid]}
                          <span class="note error"><Icon name="alert" size={14} />{depErrors[aid]}</span>
                        {:else if gain !== null && dep !== null}
                          <span class="delta-line" title="Plus-value : valeur du compte moins le total versé">
                            <Delta value={gain} words={gain > 0 ? "plus-value" : gain < 0 ? "moins-value" : "stable"} />
                            <span class="pct">{gain < 0 ? "moins-value" : "plus-value"}{dep > 0 ? `\u00a0${formatPercent(gain / dep)}` : ""}</span>
                          </span>
                        {:else}
                          <span class="pct">Pour suivre la plus-value</span>
                        {/if}
                      </td>
                    </tr>
                  {/if}
                {/each}
              {/if}
            </tbody>
          {/each}
        </table>
      </Card>

      <div class="note">
        <Field label="Note du mois" id="note-mois" hint="Un événement à garder en mémoire : achat, prime, krach… Visible dans le tableau de bord.">
          {#snippet children({ id, describedby })}
            <input {id} aria-describedby={describedby} bind:value={noteText} maxlength="500" autocomplete="off"
              placeholder="Optionnel" onblur={commitNote}
              onkeydown={(e) => {
                if (e.key === "Enter") commitNote();
                else if (e.key === "Escape") noteText = noteSaved;
              }} />
          {/snippet}
        </Field>
      </div>

      <footer class="totals">
        <div class="figure">
          <span class="fig-label">Total des comptes</span>
          <Money cents={total} size="lg" />
          {#if invalid}<span class="fig-note">avec l'ancien solde à la place du montant illisible</span>{/if}
        </div>
        <div class="figure">
          <span class="fig-label">Depuis {monthLabel(prevMonth)}</span>
          {#if hasPrev(rows)}
            <span class="fig-delta">
              <Delta value={total - prevTotal} />
              {#if prevTotal}<span class="pct">{formatPercent((total - prevTotal) / Math.abs(prevTotal))}</span>{/if}
            </span>
          {:else}
            <span class="fig-text">Premier mois saisi</span>
          {/if}
        </div>
        <div class="figure">
          {#if invalid}
            <span class="fig-label">À corriger</span>
            <span class="fig-text bad"><Icon name="alert" size={16} />{invalid} montant{invalid > 1 ? "s" : ""} illisible{invalid > 1 ? "s" : ""}</span>
          {:else if pendingAccounts}
            <span class="fig-label">À confirmer</span>
            <span class="fig-text">{pendingAccounts} compte{pendingAccounts > 1 ? "s" : ""} sur {accountCount}</span>
          {:else}
            <span class="fig-label all"><Icon name="check" size={14} />{label(month)} est complet</span>
            <Button href="/" size="sm" id="voir-tableau">Voir le tableau de bord<Icon name="arrowRight" size={16} /></Button>
          {/if}
        </div>
        <div class="side">
          <p class="save" class:error={status === "error"} role="status">
            {#if saving}Enregistrement…{:else if invalid && status !== "error"}<Icon name="alert" size={14} />Le montant illisible n'est pas enregistré{:else if status === "error"}<Icon name="alert" size={14} />{message}{:else if status === "saved"}<Icon name="check" size={14} />Enregistré{#if message}<span class="msg"> · {message}</span>{/if}{/if}
          </p>
          <p class="keys">
            <span class="pair"><kbd>Entrée</kbd> suivant ·</span>
            <span class="pair"><kbd>Maj</kbd>+<kbd>Entrée</kbd> précédent ·</span>
            <span class="pair"><kbd>Échap</kbd> annuler</span>
          </p>
          <p class="keys">
            <span class="pair"><span class="legend"></span> repris, à confirmer ·</span>
            <span class="pair"><Icon name="check" size={12} /> confirmé</span>
          </p>
        </div>
      </footer>
    {/if}
  </div>
{/if}

<style>
  .page {
    display: grid;
    gap: var(--space-5);
  }
  .load-error {
    color: var(--color-danger);
  }

  /* ---------- toolbar ---------- */
  .toolbar {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-2) var(--space-5);
  }
  .picker {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .picker h2 {
    min-width: 11ch;
    text-align: center;
    font-size: var(--text-xl);
    letter-spacing: -0.015em;
  }
  .sub {
    color: var(--color-ink-muted);
    font-size: var(--text-sm);
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: var(--control-height);
    height: var(--control-height);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--color-ink-secondary);
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out);
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  .icon-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  /* ---------- grid ---------- */
  .grid {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .c-prev {
    width: 17%;
  }
  .c-cur {
    width: 210px;
  }
  .c-delta {
    width: 27%;
  }
  thead th {
    position: sticky;
    top: var(--header-height);
    z-index: 1;
    padding: var(--space-3) var(--space-4);
    background: var(--color-surface);
    border-bottom: 1px solid var(--color-border);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
    text-align: left;
    white-space: nowrap;
  }
  thead th:first-child {
    padding-left: var(--space-6);
    border-top-left-radius: var(--radius-lg);
  }
  thead th:last-child {
    padding-right: var(--space-6);
    border-top-right-radius: var(--radius-lg);
  }
  th,
  td {
    padding: var(--space-2) var(--space-4);
    vertical-align: middle;
  }
  tr > :first-child {
    padding-left: var(--space-6);
  }
  tr > :last-child {
    padding-right: var(--space-6);
  }
  .num {
    text-align: right;
  }
  .muted {
    color: var(--color-ink-muted);
  }
  .strong {
    font-weight: var(--weight-semibold);
  }
  tbody th {
    text-align: left;
    font-weight: var(--weight-medium);
  }

  .group > * {
    padding-top: var(--space-5);
    padding-bottom: var(--space-2);
    border-top: 1px solid var(--color-border);
  }
  tbody:first-of-type .group > * {
    border-top: 0;
  }
  .group-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    margin-left: calc(-1 * var(--space-2));
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    cursor: pointer;
    text-align: left;
  }
  .group-toggle:hover {
    background: var(--color-surface-sunken);
  }
  .chev {
    display: grid;
    color: var(--color-ink-muted);
    transition: rotate var(--duration-base) var(--ease-out);
  }
  .chev.shut {
    rotate: -90deg;
  }
  .swatch {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: var(--radius-full);
  }
  .group-name {
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
    color: var(--color-ink);
  }
  .group-count {
    flex: none;
    font-size: var(--text-xs);
    font-weight: var(--weight-regular);
    color: var(--color-ink-muted);
  }

  .account th {
    padding-top: var(--space-3);
    color: var(--color-ink);
  }
  .account td {
    padding-top: var(--space-3);
    color: var(--color-ink-secondary);
  }
  .account td.muted {
    color: var(--color-ink-muted);
  }
  .row th {
    color: var(--color-ink);
  }
  .row.nested th {
    padding-left: calc(var(--space-6) + var(--space-5));
    font-weight: var(--weight-regular);
    color: var(--color-ink-secondary);
  }
  .row:hover > * {
    background: color-mix(in srgb, var(--color-surface-sunken) 60%, transparent);
  }
  .row:focus-within > * {
    background: var(--color-surface-sunken);
  }
  .row label {
    cursor: pointer;
  }
  .deposit input::placeholder {
    color: var(--color-ink-muted);
    font-weight: var(--weight-regular);
  }
  .deposit input:placeholder-shown {
    border-style: dashed;
  }
  .deposit .delta-line {
    flex-wrap: wrap;
    justify-content: flex-end;
    column-gap: var(--space-2);
  }
  .deposit .pct {
    white-space: nowrap;
  }

  /* ---------- cell ---------- */
  .cell {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
  }
  .mark {
    display: grid;
    width: 14px;
    color: var(--color-ink-muted);
  }
  .done .mark {
    color: var(--color-ink-secondary);
  }
  input {
    width: 168px;
    height: 32px;
    padding: 0 var(--space-3);
    text-align: right;
    background: var(--color-surface);
    color: var(--color-ink);
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-sm);
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums lining-nums;
    transition: border-color var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast) var(--ease-out);
  }
  input:hover {
    border-color: var(--color-ink-faint);
  }
  input:focus-visible {
    outline: none;
    border-color: var(--color-focus);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-focus) 25%, transparent);
  }
  /* Copied, not yet checked: dashed edge, sunken fill, muted regular figures. */
  .copied input {
    border-style: dashed;
    background: var(--color-surface-sunken);
    color: var(--color-ink-muted);
    font-weight: var(--weight-regular);
  }
  .copied input:focus-visible {
    border-style: solid;
    background: var(--color-surface);
    color: var(--color-ink);
  }
  .invalid input {
    border-color: var(--color-danger);
  }

  .delta {
    line-height: var(--leading-snug);
  }
  .delta-line {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
  }
  .pct {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .note {
    display: block;
    width: fit-content;
    max-width: 32ch;
    margin: 4px 0 0 auto;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    background: var(--color-loss-soft);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink);
    text-align: right;
    text-wrap: pretty;
  }
  .note :global(svg) {
    margin-right: 4px;
    vertical-align: -2px;
  }
  .note.error {
    background: none;
    padding-right: 0;
    color: var(--color-danger);
  }
  .warned input {
    border-color: var(--color-ink-secondary);
  }

  /* ---------- footer ---------- */
  .note {
    max-width: 48rem;
  }
  .totals {
    position: sticky;
    bottom: 0;
    z-index: 2;
    display: grid;
    grid-template-columns: auto auto auto minmax(0, 1fr);
    align-items: end;
    gap: var(--space-3) var(--space-10);
    margin-inline: calc(-1 * var(--space-2));
    padding: var(--space-4) var(--space-6);
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-raised);
  }
  .figure {
    display: grid;
    gap: 2px;
  }
  .fig-label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .fig-delta {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    min-height: 28px;
    align-self: end;
  }
  .fig-text {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 28px;
    font-weight: var(--weight-semibold);
  }
  .fig-label.all {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-gain);
  }
  .fig-text.bad {
    color: var(--color-danger);
  }
  .side {
    min-width: 0;
    display: grid;
    justify-items: end;
    gap: 2px;
    text-align: right;
  }
  .save {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 20px;
    font-size: var(--text-sm);
    color: var(--color-ink-secondary);
  }
  .save.error {
    color: var(--color-danger);
  }
  .msg {
    color: var(--color-ink-muted);
  }
  .keys {
    display: inline-flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: 4px;
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }
  .pair {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
  }
  .fig-note {
    max-width: 22ch;
    font-size: var(--text-xs);
    color: var(--color-danger);
  }
  kbd {
    padding: 0 4px;
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-xs);
    font: inherit;
    font-size: 0.95em;
  }
  .legend {
    display: inline-block;
    width: 18px;
    height: 10px;
    vertical-align: -1px;
    border: 1px dashed var(--color-border-strong);
    border-radius: var(--radius-xs);
    background: var(--color-surface-sunken);
  }

  @media (max-width: 1023px) {
    .toolbar {
      grid-template-columns: auto minmax(0, 1fr);
    }
    .sub {
      display: none;
    }
    .tool-actions {
      justify-self: end;
    }
    .c-delta {
      width: 22%;
    }
    input {
      width: 132px;
    }
    .totals {
      grid-template-columns: auto auto auto;
      gap: var(--space-2) var(--space-6);
    }
    .keys {
      justify-content: flex-start;
    }
    .side {
      grid-column: 1 / -1;
      justify-items: start;
      text-align: left;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .chev {
      transition: none;
    }
  }
</style>
