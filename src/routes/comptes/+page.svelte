<script lang="ts">
  import { onMount, tick } from "svelte";
  import { page } from "$app/state";
  import Card from "$lib/components/Card.svelte";
  import Button from "$lib/components/Button.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import Field from "$lib/components/Field.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PresetGrid, { assetClasses } from "$lib/components/PresetGrid.svelte";
  import { api, type Account, type Holding, type Id, type Member, type Preset } from "$lib/api";
  import { ownerGroups } from "$lib/entry";
  import { openMonthKey } from "$lib/nav";
  import { isoToFr, parseDateFr } from "$lib/dates";

  let accounts = $state<Account[] | null>(null);
  let members = $state<Member[]>([]);
  let presets = $state<Preset[]>([]);
  let holdings = $state<Holding[]>([]);
  let withHistory = $state(new Set<number>());
  let adding = $state(page.url.searchParams.has("ajouter"));
  let notice = $state("");
  let moveError = $state("");
  let moving = $state(false);

  type Draft = {
    id: Id;
    kind: string;
    label: string;
    institution: string;
    opened: string; // typed date
    owners: number[];
    closed: string; // typed date, "" = open
    holdings: { id: Id; label: string; asset_class: string }[];
    removed: number[];
  };
  let draft = $state<Draft | null>(null);
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);

  async function load() {
    const [a, m, p, h, s] = await Promise.all([
      api.listAccounts(), api.listMembers(), api.listPresets(), api.listHoldings(), api.listSnapshots(),
    ]);
    [accounts, members, presets, holdings] = [a, m, p, h];
    withHistory = new Set(s.map((x) => x.holding_id));
  }
  onMount(load);

  const preset = (kind: string) => presets.find((p) => p.kind === kind);
  const groups = $derived(accounts ? ownerGroups(accounts, members) : []);
  const supportsOf = (a: Account) => holdings.filter((h) => h.account_id === a.id);
  const classLabel = (k: string) => assetClasses.find((c) => c[0] === k)?.[1] ?? k;
  const count = (kind: string) => accounts?.filter((a) => a.kind === kind && !a.closed_on).length ?? 0;

  // Swap with the neighbour inside the owner group; the whole order is saved, every screen follows it.
  async function move(items: Account[], i: number, step: -1 | 1) {
    const [a, b] = [items[i], items[i + step]];
    const ids = groups.flatMap((g) => g.items).map((x) => (x === a ? b : x === b ? a : x).id!);
    moving = true;
    try {
      await api.reorderAccounts(ids);
      moveError = "";
      await load();
    } catch (e) {
      moveError = `Impossible de déplacer le compte : ${e}`;
    } finally {
      moving = false;
    }
    await tick();
    const btn = document.getElementById(`${step < 0 ? "monter" : "descendre"}-${a.id}`) as HTMLButtonElement | null;
    (btn && !btn.disabled ? btn : document.getElementById(`modifier-${a.id}`))?.focus();
  }

  function edit(a: Account) {
    notice = "";
    errors = {};
    draft = {
      id: a.id, kind: a.kind, label: a.label, institution: a.institution, opened: isoToFr(a.opened_on), owners: [...a.owners],
      closed: a.closed_on ? isoToFr(a.closed_on) : "",
      holdings: supportsOf(a).map((h) => ({ id: h.id, label: h.label, asset_class: h.asset_class })), removed: [],
    };
    focusEditor();
  }

  function create(p: Preset) {
    notice = "";
    errors = {};
    const first = members[0];
    draft = {
      id: null, kind: p.kind, label: first ? `${p.label} ${first.name}` : p.label, institution: "",
      opened: isoToFr(`${openMonthKey()}-01`), owners: first?.id ? [first.id] : [], closed: "", holdings: [], removed: [],
    };
    focusEditor();
  }

  async function focusEditor() {
    await tick();
    document.getElementById("compte-nom")?.focus();
  }

  function cancel() {
    const id = draft?.id;
    draft = null;
    errors = {};
    tick().then(() => document.getElementById(id ? `modifier-${id}` : "ajouter")?.focus());
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!draft) return;
    const d = draft;
    const err: Record<string, string> = {};
    if (!d.label.trim()) err.nom = "Donnez un nom à ce compte.";
    if (!d.owners.length) err.titulaires = "Choisissez au moins un titulaire.";
    const opened = parseDateFr(d.opened);
    if (!opened) err.ouverture = "Date non reconnue. Exemple : 01/11/2019.";
    const closed = d.closed.trim() ? parseDateFr(d.closed) : null;
    if (d.closed.trim() && !closed) err.cloture = "Date non reconnue. Exemple : 30/09/2026.";
    else if (opened && closed && closed < opened) err.cloture = "La clôture ne peut pas précéder l'ouverture.";
    d.holdings.forEach((h, i) => {
      if (!h.label.trim()) err[`support-${i}`] = "Nommez ce support.";
    });
    errors = err;
    if (Object.keys(err).length) {
      await tick();
      document.querySelector<HTMLElement>(".editor [aria-invalid='true'], .editor .chip.invalid")?.focus();
      return;
    }
    busy = true;
    try {
      const isNew = d.id === null;
      const id = await api.saveAccount({
        id: d.id, kind: d.kind, label: d.label.trim(), institution: d.institution.trim(), opened_on: opened!,
        closed_on: closed, owners: $state.snapshot(d.owners),
      });
      for (const h of d.removed) await api.deleteRow("holding", h);
      for (const h of d.holdings) {
        await api.saveHolding({ id: h.id, account_id: id, label: h.label.trim(), asset_class: h.asset_class });
      }
      await load();
      draft = null;
      notice = isNew
        ? `${d.label.trim()} est ajouté. Saisissez son solde dans la saisie du mois.`
        : `${d.label.trim()} est enregistré.`;
      adding = false;
      await tick();
      document.getElementById("notice")?.focus();
    } catch (x) {
      errors = { form: String(x) };
    } finally {
      busy = false;
    }
  }

  function toggleOwner(id: number) {
    if (!draft) return;
    draft.owners = draft.owners.includes(id) ? draft.owners.filter((o) => o !== id) : [...draft.owners, id];
    delete errors.titulaires;
  }

  async function addSupport() {
    if (!draft) return;
    draft.holdings.push({ id: null, label: "", asset_class: "actions" });
    await tick();
    document.getElementById(`support-${draft.holdings.length - 1}`)?.focus();
  }

  function removeSupport(i: number) {
    if (!draft) return;
    const [h] = draft.holdings.splice(i, 1);
    if (h.id !== null) draft.removed.push(h.id);
  }

  async function openAdd() {
    adding = !adding;
    draft = null;
    if (adding) {
      await tick();
      document.querySelector<HTMLElement>(".tile")?.focus();
    }
  }
</script>

{#snippet editor(d: Draft)}
  {@const p = preset(d.kind)}
  <form class="editor" class:flat={!d.id} onsubmit={save} aria-label={d.id ? `Modifier ${d.label}` : "Nouveau compte"}>
    <div class="fields">
      <Field label="Nom du compte" id="compte-nom" error={errors.nom}>
        {#snippet children({ id, describedby, invalid })}
          <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={d.label} autocomplete="off" />
        {/snippet}
      </Field>
      <Field label="Établissement" id="compte-banque">
        {#snippet children({ id, describedby })}
          <input {id} aria-describedby={describedby} bind:value={d.institution} autocomplete="off" placeholder="BoursoBank" />
        {/snippet}
      </Field>
      <Field label="Ouvert le" id="compte-ouverture" error={errors.ouverture}
        hint="Compté à partir de ce mois. Antidatez-le pour saisir l'historique.">
        {#snippet children({ id, describedby, invalid })}
          <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={d.opened} autocomplete="off" placeholder="JJ/MM/AAAA" />
        {/snippet}
      </Field>
      <Field label="Clôturé le" id="compte-cloture" error={errors.cloture}
        hint={d.closed ? "Masqué dans la saisie à partir du mois suivant." : "Laisser vide si le compte est ouvert."}>
        {#snippet children({ id, describedby, invalid })}
          <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={d.closed} autocomplete="off" placeholder="JJ/MM/AAAA" />
        {/snippet}
      </Field>
    </div>

    <fieldset class="owners" aria-describedby={errors.titulaires ? "titulaires-error" : undefined}>
      <legend>Titulaires</legend>
      <div class="chips">
        {#each members as m (m.id)}
          <button type="button" class="chip" class:invalid={!!errors.titulaires} aria-pressed={d.owners.includes(m.id!)} onclick={() => toggleOwner(m.id!)}>
            <span class="swatch" style:background={m.color} aria-hidden="true"></span>{m.name}
            {#if d.owners.includes(m.id!)}<Icon name="check" size={14} />{/if}
          </button>
        {/each}
      </div>
      {#if errors.titulaires}<p class="error" id="titulaires-error">{errors.titulaires}</p>{/if}
    </fieldset>

    <fieldset class="supports">
      <legend>Supports</legend>
      {#if !d.id && !d.holdings.length}
        <p class="hint">Un support « {p?.label} » est créé avec le compte.{#if p?.multi_holding}{" "}Ajoutez ici les autres (fonds euros, UC…).{/if}</p>
      {/if}
      {#each d.holdings as h, i (h)}
        {@const locked = h.id !== null && withHistory.has(h.id)}
        <div class="support">
          <Field label="Nom du support" id="support-{i}" error={errors[`support-${i}`]}>
            {#snippet children({ id, describedby, invalid })}
              <input {id} aria-describedby={describedby} aria-invalid={invalid} bind:value={h.label} autocomplete="off" placeholder="UC Monde" />
            {/snippet}
          </Field>
          <Field label="Classe d'actifs" id="support-{i}-classe">
            {#snippet children({ id, describedby })}
              <select {id} aria-describedby={describedby} bind:value={h.asset_class}>
                {#each assetClasses as [k, l] (k)}<option value={k}>{l}</option>{/each}
              </select>
            {/snippet}
          </Field>
          {#if d.holdings.length > 1 || !d.id}
            <button type="button" class="icon-btn" onclick={() => removeSupport(i)} disabled={locked}
              aria-label="Retirer le support {h.label}" title={locked ? "Ce support a un historique de soldes : il ne peut pas être retiré" : undefined}>
              <Icon name="close" size={16} />
            </button>
          {/if}
        </div>
      {/each}
      {#if p?.multi_holding}
        <Button variant="ghost" size="sm" onclick={addSupport}><Icon name="plus" size={16} />Ajouter un support</Button>
      {/if}
    </fieldset>

    {#if errors.form}<p class="error" role="alert">{errors.form}</p>{/if}
    <div class="editor-actions">
      <Button type="submit" disabled={busy}>{d.id ? "Enregistrer" : "Ajouter ce compte"}</Button>
      <Button variant="ghost" onclick={cancel}>Annuler</Button>
    </div>
  </form>
{/snippet}

{#if accounts && !accounts.length && !adding && !draft}
  <Card>
    <EmptyState icon="accounts" title="Aucun compte pour l'instant"
      text="Comptes courants, Livret A, PEA, assurance-vie… Chaque compte apparaîtra ici avec ses titulaires et son établissement.">
      {#snippet action()}
        <Button onclick={openAdd}><Icon name="plus" size={16} />Ajouter un compte</Button>
      {/snippet}
    </EmptyState>
  </Card>
{:else if accounts}
  <div class="page">
    {#if notice}
      <p class="notice" id="notice" tabindex="-1" role="status">
        <Icon name="check" size={16} />{notice}
        {#if notice.includes("saisie")}<a href="/saisie">Ouvrir la saisie du mois</a>{/if}
      </p>
    {/if}

    {#if adding || (draft && !draft.id)}
      <Card title={draft && !draft.id ? `Nouveau compte : ${preset(draft.kind)?.label}` : "Quel type de compte ajouter ?"}>
        {#if draft && !draft.id}
          {@render editor(draft)}
        {:else}
          <PresetGrid {presets} {count} onpick={create} />
          <div class="editor-actions"><Button variant="ghost" onclick={() => (adding = false)}>Annuler</Button></div>
        {/if}
      </Card>
    {/if}

    <Card title="Comptes de la famille" padded={false}>
      {#snippet actions()}
        {#if !adding && !(draft && !draft.id)}
          <Button variant="secondary" size="sm" id="ajouter" onclick={openAdd}><Icon name="plus" size={16} />Ajouter un compte</Button>
        {/if}
      {/snippet}
      {#if moveError}<p class="error move-error" role="alert">{moveError}</p>{/if}
      <table>
        <thead>
          <tr><th scope="col">Compte</th><th scope="col">Établissement</th><th scope="col">Supports</th><th scope="col"><span class="sr-only">Actions</span></th></tr>
        </thead>
        {#each groups as g (g.key)}
          <tbody>
            <tr class="group">
              <th colspan="4" scope="rowgroup">
                {#if g.color}<span class="swatch" style:background={g.color} aria-hidden="true"></span>{/if}{g.label}
                <span class="muted">{g.items.length} compte{g.items.length > 1 ? "s" : ""}</span>
              </th>
            </tr>
            {#each g.items as a, i (a.id)}
              {@const sup = supportsOf(a)}
              <tr class:closed={!!a.closed_on}>
                <th scope="row">
                  <span class="name">{a.label}</span>
                  <span class="kind">{preset(a.kind)?.label ?? a.kind}{#if a.closed_on}{` · clôturé le ${isoToFr(a.closed_on)}`}{/if}</span>
                </th>
                <td>{a.institution || "—"}</td>
                <td>{sup.length > 1 ? sup.map((h) => h.label).join(", ") : classLabel(sup[0]?.asset_class ?? "")}</td>
                <td class="act">
                  {#if draft?.id !== a.id}
                    {#if g.items.length > 1}
                      <span class="reorder">
                        <Button variant="ghost" size="sm" id="monter-{a.id}" disabled={moving || i === 0} onclick={() => move(g.items, i, -1)} aria-label="Monter {a.label}" title="Monter"><Icon name="chevronUp" size={16} /></Button>
                        <Button variant="ghost" size="sm" id="descendre-{a.id}" disabled={moving || i === g.items.length - 1} onclick={() => move(g.items, i, 1)} aria-label="Descendre {a.label}" title="Descendre"><Icon name="chevronDown" size={16} /></Button>
                      </span>
                    {/if}
                    <Button variant="ghost" size="sm" id="modifier-{a.id}" onclick={() => edit(a)} aria-label="Modifier {a.label}">Modifier</Button>
                  {/if}
                </td>
              </tr>
              {#if draft && draft.id === a.id}
                <tr class="editing"><td colspan="4">{@render editor(draft)}</td></tr>
              {/if}
            {/each}
          </tbody>
        {/each}
      </table>
    </Card>
  </div>
{/if}

<style>
  .page {
    display: grid;
    gap: var(--space-6);
  }
  .notice {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    background: var(--color-surface);
    border: var(--border-card);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-card);
    outline: none;
  }
  .notice a {
    margin-left: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  thead th {
    padding: var(--space-2) var(--space-4);
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
    text-align: left;
    border-bottom: 1px solid var(--color-border);
  }
  th,
  td {
    padding: var(--space-3) var(--space-4);
    text-align: left;
    vertical-align: middle;
  }
  tr > :first-child {
    padding-left: var(--space-6);
  }
  tr > :last-child {
    padding-right: var(--space-6);
  }
  tbody tr:not(.group, .editing) > * {
    border-top: 1px solid var(--color-border);
  }
  .group th {
    padding-top: var(--space-6);
    padding-bottom: var(--space-2);
    font-size: var(--text-md);
    font-weight: var(--weight-semibold);
  }
  tbody:first-of-type .group th {
    padding-top: var(--space-4);
  }
  .group .swatch {
    display: inline-block;
    margin-right: var(--space-2);
  }
  .muted {
    margin-left: var(--space-2);
    font-size: var(--text-xs);
    font-weight: var(--weight-regular);
    color: var(--color-ink-muted);
  }
  tbody th {
    font-weight: var(--weight-medium);
  }
  .name,
  .kind {
    display: block;
  }
  .kind {
    font-size: var(--text-xs);
    font-weight: var(--weight-regular);
    color: var(--color-ink-muted);
  }
  td {
    color: var(--color-ink-secondary);
  }
  .closed .name,
  .closed td {
    color: var(--color-ink-muted);
  }
  .act {
    width: 1%;
    text-align: right;
    white-space: nowrap;
  }
  .editing > td {
    padding-top: 0;
    padding-bottom: var(--space-5);
  }

  /* ---------- editor ---------- */
  .editor {
    display: grid;
    gap: var(--space-5);
    padding: var(--space-5);
    background: var(--color-surface-sunken);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
  }
  .editor.flat {
    padding: 0;
    background: none;
    border: 0;
  }
  .fields {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 0.8fr) minmax(0, 0.8fr);
    gap: var(--space-4);
    align-items: start;
  }
  fieldset {
    margin: 0;
    min-width: 0;
    border: 0;
    padding: 0;
    display: grid;
    gap: var(--space-2);
    justify-items: start;
  }
  legend {
    padding: 0;
    margin-bottom: var(--space-1);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-secondary);
  }
  .hint {
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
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
    color: var(--color-ink);
  }
  .chip.invalid {
    border-color: var(--color-danger);
  }
  .swatch {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
  }
  .group .swatch {
    width: 10px;
    height: 10px;
  }
  .support {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) var(--control-height);
    gap: var(--space-4);
    align-items: end;
    width: 100%;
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
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--color-surface);
    color: var(--color-ink);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .supports :global(.btn) {
    margin-left: calc(-1 * var(--space-3));
  }
  .error {
    font-size: var(--text-xs);
    color: var(--color-danger);
  }
  .reorder :global(.btn) {
    width: var(--control-height-sm);
    padding: 0;
  }
  .move-error {
    padding: var(--space-3) var(--space-4) 0;
  }
  .editor-actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
  @media (max-width: 1023px) {
    .fields {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    }
  }
</style>
