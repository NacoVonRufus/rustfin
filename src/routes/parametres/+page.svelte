<script lang="ts">
  import Card from "$lib/components/Card.svelte";
  import Field from "$lib/components/Field.svelte";
  import Money from "$lib/components/Money.svelte";
  import Delta from "$lib/components/Delta.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Button from "$lib/components/Button.svelte";
  import { theme, setTheme, type ThemePref } from "$lib/theme.svelte";
  import { api, type SyncConfig } from "$lib/api";
  import { app, refreshFamily, sync } from "$lib/app.svelte";
  import { save, open } from "@tauri-apps/plugin-dialog";
  import { goto } from "$app/navigation";
  import { monthLong } from "$lib/charts";

  let dataPath = $state("");
  api.dataPath().then((p) => (dataPath = p), () => {});
  const backupsDir = $derived(dataPath.replace(/rustfin\.sqlite$/, "backups"));

  // One message line for the « Données » card: what just happened, or why it failed.
  let dataMsg = $state<{ ok: boolean; text: string } | null>(null);
  let busy = $state(false);
  let restorePath = $state<string | null>(null);
  const today = () => new Date().toISOString().slice(0, 10);
  const fileName = (p: string) => p.split(/[\\/]/).pop();

  async function run(task: () => Promise<string | null>) {
    busy = true;
    dataMsg = null;
    try {
      const text = await task();
      if (text) dataMsg = { ok: true, text };
    } catch (e) {
      dataMsg = { ok: false, text: String(e) };
    } finally {
      busy = false;
    }
  }

  const exportDb = () =>
    run(async () => {
      const path = await save({
        title: "Enregistrer une sauvegarde RustFin",
        defaultPath: `RustFin-sauvegarde-${today()}.sqlite`,
        filters: [{ name: "Sauvegarde RustFin", extensions: ["sqlite"] }],
      });
      if (!path) return null;
      await api.exportDb(path);
      return `Sauvegarde enregistrée : ${path}`;
    });

  const exportCsv = () =>
    run(async () => {
      const path = await save({
        title: "Exporter les soldes en CSV",
        defaultPath: `RustFin-soldes-${today()}.csv`,
        filters: [{ name: "CSV (tableur)", extensions: ["csv"] }],
      });
      if (!path) return null;
      await api.exportCsv(path);
      return `Fichier CSV enregistré : ${path}`;
    });

  const pickRestore = () =>
    run(async () => {
      const path = await open({
        title: "Choisir une sauvegarde RustFin",
        filters: [{ name: "Sauvegarde RustFin", extensions: ["sqlite", "db"] }],
      });
      restorePath = typeof path === "string" ? path : null;
      return null;
    });

  const restore = () =>
    run(async () => {
      const path = restorePath!;
      restorePath = null;
      await api.importDb(path);
      await refreshFamily();
      await goto("/");
      return `Sauvegarde restaurée depuis ${fileName(path)}.`;
    });

  // Cloud: the form starts from the saved settings; the secret is never sent back, empty = keep it.
  let cloud = $state<SyncConfig>({ endpoint: "", bucket: "", access_key: "", secret_key: "" });
  let cloudSaved = $state(false);
  let cloudBusy = $state(false);
  let cloudMsg = $state<{ ok: boolean; text: string } | null>(null);
  api.syncConfigGet().then((c) => {
    if (c) [cloud, cloudSaved] = [c, true];
  }, () => {});
  const time = (d: Date) => d.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

  async function cloudTask(task: () => Promise<string>) {
    cloudBusy = true;
    cloudMsg = null;
    try {
      cloudMsg = { ok: true, text: await task() };
    } catch (e) {
      cloudMsg = { ok: false, text: String(e) };
    } finally {
      cloudBusy = false;
    }
  }
  const saveCloud = () =>
    cloudTask(async () => {
      await api.syncConfigSave(cloud);
      [cloud.secret_key, cloudSaved, sync.on, sync.running] = ["", true, true, true];
      return "Connexion à R2 réussie.";
    });
  const disableCloud = () =>
    cloudTask(async () => {
      await api.syncDisable();
      [cloudSaved, sync.on, sync.error, sync.at] = [false, false, null, null];
      return "Synchronisation désactivée. La copie dans le cloud n'a pas été effacée.";
    });

  let cpiLast = $state<string | null>(null);
  let cpiMsg = $state<{ ok: boolean; text: string } | null>(null);
  let cpiBusy = $state(false);
  api.cpiLastMonth().then((m) => (cpiLast = m), () => {});

  async function updateCpi() {
    cpiBusy = true;
    cpiMsg = null;
    try {
      const before = cpiLast;
      cpiLast = await api.updateCpi();
      cpiMsg = { ok: true, text: cpiLast === before ? "Indices à jour : rien de nouveau publié par l'INSEE." : "Indices mis à jour." };
    } catch (e) {
      cpiMsg = { ok: false, text: String(e) };
    } finally {
      cpiBusy = false;
    }
  }

  let confirming = $state(false);
  let removing = $state(false);
  let removeError = $state("");

  async function removeDemo() {
    removing = true;
    removeError = "";
    try {
      await api.removeDemo();
      await refreshFamily(); // no family any more: the layout opens the setup wizard
    } catch (e) {
      removeError = `La suppression a échoué : ${e}`;
      removing = false;
    }
  }
</script>

<div class="page">
  {#if app.family?.is_demo}
    <Card title="Données d'exemple">
      <p class="intro">
        {app.family.name} est une famille fictive. Supprimez-la pour décrire la vôtre : la configuration reprendra au début.
      </p>
      <div class="confirm" aria-live="polite">
        {#if !confirming}
          <Button variant="secondary" onclick={() => (confirming = true)}>Supprimer les données d'exemple</Button>
        {:else}
          <span>Tout ce qui concerne {app.family.name} sera effacé.</span>
          <Button onclick={removeDemo} disabled={removing}>Supprimer définitivement</Button>
          <Button variant="ghost" onclick={() => (confirming = false)} disabled={removing}>Annuler</Button>
        {/if}
      </div>
      {#if removeError}<p class="error" role="alert">{removeError}</p>{/if}
    </Card>
  {/if}

  <Card title="Apparence">
    <div class="narrow">
      <Field label="Thème" id="theme" hint="« Système » suit le réglage clair ou sombre de l'ordinateur.">
        {#snippet children({ id, describedby })}
          <select
            {id}
            aria-describedby={describedby}
            value={theme.pref}
            onchange={(e) => setTheme(e.currentTarget.value as ThemePref)}
          >
            <option value="system">Système</option>
            <option value="light">Clair</option>
            <option value="dark">Sombre</option>
          </select>
        {/snippet}
      </Field>
    </div>
  </Card>

  <Card title="Affichage des montants">
    <p class="intro">Exemple fictif : voici comment RustFin présentera vos montants et leurs variations.</p>
    <div class="sample">
      <div class="hero">
        <span class="sample-label">Patrimoine net</span>
        <Money cents={24831542} size="hero" />
        <span class="deltas">
          <Delta value={512000} label="sur un mois" />
          <Delta value={0.021} unit="percent" />
        </span>
      </div>
      <table>
        <caption class="sr-only">Exemples de variations</caption>
        <thead>
          <tr><th scope="col">Compte</th><th scope="col" class="r">Solde</th><th scope="col" class="r">Sur un mois</th></tr>
        </thead>
        <tbody>
          <tr><td>Livret A</td><td class="r"><Money cents={1980000} /></td><td class="r"><Delta value={30000} /></td></tr>
          <tr><td>PEA</td><td class="r"><Money cents={4312055} /></td><td class="r"><Delta value={-64010} /></td></tr>
          <tr><td>Compte courant</td><td class="r"><Money cents={241087} /></td><td class="r"><Delta value={0} /></td></tr>
        </tbody>
      </table>
    </div>
  </Card>

  <Card title="Inflation">
    <p class="intro">
      « Hors inflation » sur le tableau de bord exprime les montants passés en euros du dernier mois, avec l'indice des
      prix à la consommation de l'INSEE{#if cpiLast}, connu jusqu'à {monthLong(cpiLast)}{/if}. Au-delà, l'indice est
      supposé stable.
    </p>
    <div class="actions">
      <Button variant="secondary" onclick={updateCpi} disabled={cpiBusy}>
        {cpiBusy ? "Mise à jour…" : "Mettre à jour depuis l'INSEE"}
      </Button>
    </div>
    <div aria-live="polite">
      {#if cpiMsg}
        <p class={cpiMsg.ok ? "done" : "error"} role={cpiMsg.ok ? undefined : "alert"}>{cpiMsg.text}</p>
      {/if}
    </div>
  </Card>

  <Card title="Données">
    {#if sync.on}
      <p class="data"><Icon name="cloud" size={18} />Les données vivent dans un fichier sur cet ordinateur, synchronisé avec votre espace Cloudflare R2 (voir « Cloud » ci-dessous).</p>
    {:else}
      <p class="data"><Icon name="lock" size={18} />Toutes les données restent dans un seul fichier sur cet ordinateur. Rien n'est envoyé en ligne : seule la mise à jour de l'inflation contacte l'INSEE, à votre demande.</p>
    {/if}
    {#if dataPath}
      <dl class="paths">
        <dt>Fichier de données</dt>
        <dd><code>{dataPath}</code></dd>
        <dt>Copies automatiques</dt>
        <dd><code>{backupsDir}</code> — une copie à chaque démarrage, les 10 dernières sont gardées.</dd>
      </dl>
    {/if}
    <div class="actions">
      <Button variant="secondary" onclick={exportDb} disabled={busy}>Exporter une sauvegarde…</Button>
      <Button variant="secondary" onclick={pickRestore} disabled={busy}>Restaurer une sauvegarde…</Button>
      <Button variant="ghost" onclick={exportCsv} disabled={busy}>Exporter les soldes en CSV…</Button>
    </div>
    <div aria-live="polite">
      {#if restorePath}
        <div class="confirm restore">
          <span>
            Remplacer toutes les données actuelles par <strong>{fileName(restorePath)}</strong> ? Une copie des données
            actuelles est gardée à côté du fichier de données (<code>rustfin.sqlite.bak</code>).{#if sync.on}
              La sauvegarde restaurée sera aussi envoyée au cloud, pour tous les appareils.{/if}
          </span>
          <Button onclick={restore} disabled={busy}>Restaurer cette sauvegarde</Button>
          <Button variant="ghost" onclick={() => (restorePath = null)} disabled={busy}>Annuler</Button>
        </div>
      {/if}
      {#if dataMsg}
        <p class={dataMsg.ok ? "done" : "error"} role={dataMsg.ok ? undefined : "alert"}>{dataMsg.text}</p>
      {/if}
    </div>
  </Card>

  <div id="cloud">
    <Card title="Cloud (Cloudflare R2)">
      <p class="intro">
        Synchronise les données avec un bucket R2 : une copie à l'abri hors de cet ordinateur, partagée entre les appareils
        qui utilisent les mêmes clés. Les modifications faites en même temps sur deux appareils sont fusionnées ligne par
        ligne ; si la même valeur a changé des deux côtés, la dernière synchronisée l'emporte. Créez dans Cloudflare un
        jeton d'API « Object Read &amp; Write » limité à ce bucket.
      </p>
      <form
        class="cloud-form"
        onsubmit={(e) => {
          e.preventDefault();
          saveCloud();
        }}
      >
        <Field label="Adresse S3 du compte" id="r2-endpoint" hint="https://<identifiant du compte>.r2.cloudflarestorage.com">
          {#snippet children({ id, describedby })}
            <input {id} aria-describedby={describedby} type="url" required autocomplete="off" spellcheck="false" bind:value={cloud.endpoint} />
          {/snippet}
        </Field>
        <Field label="Bucket" id="r2-bucket">
          {#snippet children({ id, describedby })}
            <input {id} aria-describedby={describedby} required autocomplete="off" spellcheck="false" bind:value={cloud.bucket} />
          {/snippet}
        </Field>
        <Field label="Identifiant de clé d'accès" id="r2-key">
          {#snippet children({ id, describedby })}
            <input {id} aria-describedby={describedby} required autocomplete="off" spellcheck="false" bind:value={cloud.access_key} />
          {/snippet}
        </Field>
        <Field label="Clé d'accès secrète" id="r2-secret" hint={cloudSaved ? "Laissez vide pour garder la clé enregistrée." : undefined}>
          {#snippet children({ id, describedby })}
            <input {id} aria-describedby={describedby} type="password" required={!cloudSaved} autocomplete="off" bind:value={cloud.secret_key} />
          {/snippet}
        </Field>
        <div class="actions">
          <Button type="submit" disabled={cloudBusy}>{cloudBusy ? "Vérification…" : cloudSaved ? "Enregistrer" : "Activer la synchronisation"}</Button>
          {#if cloudSaved}
            <Button
              variant="secondary"
              onclick={() => cloudTask(async () => ((sync.running = true), await api.syncNow(), ""))}
              disabled={cloudBusy || sync.running}>Synchroniser maintenant</Button
            >
            <Button variant="ghost" onclick={disableCloud} disabled={cloudBusy}>Désactiver</Button>
          {/if}
        </div>
      </form>
      <!-- Only answers to the user's own clicks are live; the 30 s status below would chatter. -->
      <div aria-live="polite">
        {#if cloudMsg?.text}
          <p class={cloudMsg.ok ? "done" : "error"} role={cloudMsg.ok ? undefined : "alert"}>{cloudMsg.text}</p>
        {/if}
      </div>
      {#if sync.on}
        {#if sync.running}
          <p class="done">Synchronisation en cours…</p>
        {:else if sync.error}
          <p class="error">La dernière synchronisation a échoué. {sync.error}. Nouvel essai automatique dans 30 secondes.</p>
        {:else if sync.at}
          <p class="done">Synchronisé à {time(sync.at)}.</p>
        {/if}
      {/if}
    </Card>
  </div>
</div>

<style>
  .page {
    display: grid;
    gap: var(--space-6);
  }
  .confirm {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }
  .error {
    margin-top: var(--space-3);
    color: var(--color-danger);
  }
  .narrow {
    max-width: 320px;
  }
  .intro {
    color: var(--color-ink-muted);
    margin-bottom: var(--space-5);
  }
  .sample {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr);
    gap: var(--space-8);
    align-items: start;
  }
  .hero {
    display: grid;
    gap: var(--space-2);
  }
  .sample-label {
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
  }
  .deltas {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  th {
    padding: var(--space-2) 0;
    font-size: var(--text-xs);
    font-weight: var(--weight-medium);
    color: var(--color-ink-muted);
    text-align: left;
    border-bottom: 1px solid var(--color-border);
  }
  td {
    padding: var(--space-3) 0;
    border-bottom: 1px solid var(--color-border);
  }
  tr:last-child td {
    border-bottom: 0;
  }
  .r {
    text-align: right;
  }
  .data {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--color-ink-secondary);
  }
  .paths {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: var(--space-2) var(--space-4);
    margin: var(--space-5) 0;
    font-size: var(--text-sm);
  }
  .paths dt {
    color: var(--color-ink-muted);
  }
  .paths dd {
    margin: 0;
    color: var(--color-ink-secondary);
    overflow-wrap: anywhere;
  }
  code {
    font-family: inherit;
    font-size: var(--text-sm);
    color: var(--color-ink);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  .cloud-form {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
  }
  .cloud-form .actions {
    grid-column: 1 / -1;
  }
  @media (max-width: 1023px) {
    .cloud-form {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .restore {
    margin-top: var(--space-4);
  }
  .done {
    margin-top: var(--space-3);
    color: var(--color-ink-secondary);
    overflow-wrap: anywhere;
  }
  .data :global(svg) {
    color: var(--color-ink-muted);
  }
  @media (max-width: 1023px) {
    .sample {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-6);
    }
  }
</style>
