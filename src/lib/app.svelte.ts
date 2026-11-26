import { api, type Family, type SyncEvent } from "$lib/api";
import { listen } from "@tauri-apps/api/event";
import { openMonthKey } from "$lib/nav";

// family: undefined = not loaded yet, null = empty DB (the setup wizard takes over).
// pending: accounts of the open month not yet confirmed (drives the « à saisir » dot).
export const app = $state<{ family: Family | null | undefined; pending: number }>({ family: undefined, pending: 0 });

/** Cloud sync: on = configured; running = asked from Paramètres, waiting for the thread's report;
 *  incoming = another device's changes merged, page not refreshed yet. */
export const sync = $state<{ on: boolean; running: boolean; at: Date | null; error: string | null; incoming: boolean }>({
  on: false,
  running: false,
  at: null,
  error: null,
  incoming: false,
});

export async function watchSync(): Promise<void> {
  sync.on = !!(await api.syncConfigGet());
  await listen<SyncEvent>("sync", ({ payload: e }) => {
    sync.on = true;
    sync.running = false;
    sync.error = e.error;
    if (e.ok) sync.at = new Date();
    if (e.pulled) sync.incoming = true;
  });
}

export async function refreshFamily(): Promise<void> {
  app.family = await api.getFamily();
  await refreshPending();
}

export async function refreshPending(): Promise<void> {
  try {
    const rows = app.family ? await api.entryGrid(openMonthKey()) : [];
    app.pending = new Set(rows.filter((r) => r.cents === null || !r.confirmed).map((r) => r.account_id)).size;
  } catch {
    app.pending = 0; // the dot is a hint only
  }
}

/** Wizard step to resume after a crash or restart; cleared when setup finishes. */
const KEY = "rustfin-setup-step";
export const setupStep = {
  get: (): string | null => {
    try {
      return localStorage.getItem(KEY);
    } catch {
      return null;
    }
  },
  set: (step: string | null) => {
    try {
      if (step) localStorage.setItem(KEY, step);
      else localStorage.removeItem(KEY);
    } catch {
      /* private storage off: resuming is a convenience only */
    }
  },
};
