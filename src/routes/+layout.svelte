<script lang="ts">
  import "../styles/tokens.css";
  import "../styles/app.css";
  import { page } from "$app/state";
  import Icon from "$lib/components/Icon.svelte";
  import { sections, settings, sectionFor, openMonth } from "$lib/nav";
  import { isDark, toggleTheme } from "$lib/theme.svelte";
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { app, refreshFamily, setupStep, sync, watchSync } from "$lib/app.svelte";

  let { children } = $props();

  // The setup wizard lives at /bienvenue, outside the shell. An empty DB, or a setup interrupted
  // by a crash or a restart, sends the user back there.
  const inSetup = $derived(page.url.pathname.startsWith("/bienvenue"));
  let loadError = $state("");
  onMount(() => {
    refreshFamily().catch((e) => (loadError = String(e)));
    watchSync().catch(() => {}); // sync status is a hint; Paramètres shows the errors
  });
  $effect(() => {
    if (app.family === undefined || inSetup) return;
    const step = setupStep.get();
    if (app.family === null) goto("/bienvenue");
    else if (step) goto(`/bienvenue?etape=${step}`);
  });

  const current = $derived(sectionFor(page.url.pathname));
  const month = openMonth();
</script>

<svelte:head>
  <title>{current ? `${current.label} · RustFin` : "RustFin"}</title>
</svelte:head>

{#if inSetup}
  {@render children()}
{:else if loadError}
  <p class="load-error" role="alert">Impossible d'ouvrir les données : {loadError}</p>
{:else if app.family}
<a class="skip" href="#contenu">Aller au contenu</a>

<div class="shell">
  <aside class="sidebar">
    <a class="brand" href="/" aria-label="RustFin, tableau de bord">
      <span class="logo" aria-hidden="true"><span>R<small>€</small></span></span>
      <span class="brand-name">RustFin</span>
    </a>

    <nav aria-label="Sections">
      <ul>
        {#each sections as s (s.href)}
          <li>
            <a href={s.href} aria-current={current === s ? "page" : undefined}>
              <Icon name={s.icon} />
              <span class="label">{s.label}</span>
              {#if s.href === "/saisie" && app.pending}
                <span class="pending"><span class="sr-only">, {month} à saisir</span></span>
              {/if}
            </a>
          </li>
        {/each}
      </ul>
      <ul class="bottom">
        <li>
          <a href={settings.href} aria-current={current === settings ? "page" : undefined}>
            <Icon name={settings.icon} />
            <span class="label">{settings.label}</span>
          </a>
        </li>
      </ul>
    </nav>

    <div class="foot">
      <button class="theme" type="button" onclick={toggleTheme}>
        <Icon name={isDark() ? "sun" : "moon"} />
        <span class="label">{isDark() ? "Thème clair" : "Thème sombre"}</span>
      </button>
      {#if sync.on}
        <a class="local" href="/parametres#cloud">
          <Icon name={sync.error ? "alert" : "cloud"} size={16} />
          <span class="label">{sync.error ? "Cloud : non synchronisé" : sync.at ? "Synchronisé" : "Synchronisation…"}</span>
        </a>
      {:else}
        <p class="local">
          <Icon name="lock" size={16} />
          <span class="label">Données locales</span>
        </p>
      {/if}
    </div>
  </aside>

  <div class="main">
    <header class="topbar">
      <h1>{current?.label ?? "Page introuvable"}</h1>
      <p class="month">
        <Icon name="calendar" size={16} />
        <span><span class="month-label">Mois ouvert</span> {month}</span>
      </p>
    </header>
    <main id="contenu" tabindex="-1">
      {#if sync.incoming}
        <p class="demo" role="status">
          <Icon name="cloud" size={16} />
          <span>Des modifications faites sur un autre appareil ont été reçues.</span>
          <button class="link" type="button" onclick={() => location.reload()}>Actualiser l'affichage</button>
        </p>
      {/if}
      {#if app.family.is_demo}
        <p class="demo">
          <Icon name="info" size={16} />
          <span>Vous explorez <strong>{app.family.name}</strong>, une famille fictive. Supprimez-la dans <a href="/parametres">Paramètres</a> pour saisir la vôtre.</span>
        </p>
      {/if}
      {@render children()}
    </main>
  </div>
</div>
{/if}

<style>
  .skip {
    position: absolute;
    left: var(--space-4);
    top: -100px;
    z-index: 10;
    padding: var(--space-2) var(--space-3);
    background: var(--color-surface);
    border-radius: var(--radius-sm);
    box-shadow: var(--shadow-raised);
  }
  .skip:focus {
    top: var(--space-4);
  }

  .shell {
    display: grid;
    grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    height: 100vh; /* app window: the sidebar stays put, only the main column scrolls */
  }

  /* ---------- Sidebar ---------- */
  .sidebar {
    position: relative;
    z-index: 2; /* rail tooltips overlap the main column at 900 px */
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    padding: var(--space-4) var(--space-3);
    background: var(--color-sidebar);
    border-right: 1px solid var(--color-border);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: 40px;
    padding: 0 var(--space-2);
    color: var(--color-ink);
    text-decoration: none;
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
    font-weight: var(--weight-semibold);
    letter-spacing: -0.02em;
  }
  /* « centimes en retrait » in the mark: the € tail sits smaller and quieter, like on every amount */
  .logo small {
    margin-left: 1px;
    font-size: 0.7em;
    opacity: 0.75;
  }
  nav {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-height: 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  nav a,
  .theme {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: 38px;
    padding: 0 var(--space-3);
    border-radius: var(--radius-md);
    color: var(--color-ink-secondary);
    text-decoration: none;
    font-weight: var(--weight-medium);
    transition:
      background-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }
  nav a :global(svg),
  .theme :global(svg) {
    color: var(--color-ink-muted);
    transition: color var(--duration-fast) var(--ease-out);
  }
  nav a:hover,
  .theme:hover {
    background: var(--color-surface-sunken);
    color: var(--color-ink);
  }
  nav a[aria-current="page"] {
    background: var(--color-accent-soft);
    color: var(--color-accent);
  }
  nav a[aria-current="page"] :global(svg) {
    color: var(--color-accent);
  }
  .pending {
    width: 7px;
    height: 7px;
    margin-left: auto;
    border-radius: var(--radius-full);
    background: var(--color-accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 18%, transparent);
  }
  .foot {
    display: grid;
    gap: var(--space-2);
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-border);
  }
  .theme {
    width: 100%;
    background: none;
    border: 0;
    cursor: pointer;
    font-size: var(--text-md);
  }
  .local {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-3);
    font-size: var(--text-xs);
    color: var(--color-ink-muted);
  }

  /* ---------- Main ---------- */
  .main {
    position: relative; /* contains .sr-only and other absolute children, or they stretch the document past 100vh */
    min-width: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  .topbar {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: var(--space-4);
    height: var(--header-height);
    flex-shrink: 0; /* .main is a flex column: a long page must not squash the header */
    padding: 0 var(--space-8);
    background: color-mix(in srgb, var(--color-bg) 92%, transparent);
    backdrop-filter: saturate(1.4) blur(8px);
    border-bottom: 1px solid var(--color-border);
  }
  h1 {
    flex: 1;
    min-width: 0;
    font-size: var(--text-xl);
    letter-spacing: -0.015em;
    line-height: var(--leading-tight);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .month {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--control-height-sm);
    padding: 0 var(--space-3);
    background: var(--color-surface);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-full);
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-ink);
    white-space: nowrap;
  }
  .month :global(svg) {
    color: var(--color-ink-muted);
  }
  .month-label {
    color: var(--color-ink-muted);
    font-weight: var(--weight-regular);
  }
  main {
    width: 100%;
    max-width: var(--content-max);
    margin-inline: auto;
    padding: var(--space-8);
    outline: none;
  }

  .demo {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-6);
    padding: var(--space-2) var(--space-4);
    background: var(--color-surface-sunken);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
    color: var(--color-ink-secondary);
  }
  .demo :global(svg) {
    color: var(--color-ink-muted);
  }
  .demo strong {
    font-weight: var(--weight-semibold);
    color: var(--color-ink);
  }
  a.local {
    text-decoration: none;
    border-radius: var(--radius-sm);
  }
  a.local:hover {
    color: var(--color-ink-secondary);
  }
  .link {
    margin-left: auto;
    padding: 0;
    background: none;
    border: 0;
    font: inherit;
    font-weight: var(--weight-medium);
    color: var(--color-accent);
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .load-error {
    padding: var(--space-8);
    color: var(--color-danger);
  }

  /* ---------- 900 px: icon rail ---------- */
  @media (max-width: 1023px) {
    .shell {
      grid-template-columns: var(--sidebar-rail) minmax(0, 1fr);
    }
    .sidebar {
      padding-inline: var(--space-3);
      align-items: stretch;
    }
    .brand-name {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip: rect(0, 0, 0, 0);
      white-space: nowrap;
    }
    /* Labels become tooltips: still in the accessibility tree, shown on hover and keyboard focus. */
    .label {
      position: absolute;
      left: calc(100% + var(--space-3));
      top: 50%;
      translate: -4px -50%;
      padding: var(--space-1) var(--space-2);
      background: var(--color-surface);
      color: var(--color-ink);
      border: 1px solid var(--color-border);
      border-radius: var(--radius-sm);
      box-shadow: var(--shadow-raised);
      font-size: var(--text-sm);
      font-weight: var(--weight-medium);
      white-space: nowrap;
      opacity: 0;
      pointer-events: none;
      transition:
        opacity var(--duration-fast) var(--ease-out),
        translate var(--duration-fast) var(--ease-out);
    }
    :is(nav a, .theme, .local):is(:hover, :focus-visible) .label {
      opacity: 1;
      translate: 0 -50%;
    }
    .brand,
    nav a,
    .theme,
    .local {
      justify-content: center;
      padding: 0;
    }
    .brand {
      padding: 0;
    }
    .pending {
      position: absolute;
      top: 7px;
      right: 9px;
      margin: 0;
    }
    .topbar,
    main {
      padding-inline: var(--space-6);
    }
    .month-label {
      display: none;
    }
  }
</style>
