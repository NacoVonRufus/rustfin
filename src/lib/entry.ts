// Pure rules of the « Saisie du mois » grid, kept here so scripts/money.test.mjs can check them.
import { formatEurosWhole, formatPercent } from "./money.ts";

/** A month-over-month change beyond ±50 % is probably a typo (a missing or extra digit). */
export const CHANGE_LIMIT = 0.5;

/**
 * Warnings for one cell (never blocking). `prev` is last month's balance, `cents` the value entered
 * this month, `accountCents` the whole account this month, `ceiling` its regulated ceiling if any.
 */
export function entryWarnings(prev: number | null, cents: number | null, accountCents: number, ceiling: number | null): string[] {
  if (cents === null) return [];
  const w: string[] = [];
  if (prev) {
    const r = (cents - prev) / Math.abs(prev);
    if (Math.abs(r) > CHANGE_LIMIT) w.push(`${formatPercent(r)} en un mois : vérifiez le montant.`);
  }
  if (ceiling !== null && accountCents > ceiling) w.push(`Au-dessus du plafond de ${formatEurosWhole(ceiling)}.`);
  return w;
}

export type OwnerGroup<T> = { key: string; label: string; color: string | null; items: T[] };

/**
 * Items grouped by who owns them: each member alone (member order), then joint ownerships, then
 * « Sans titulaire ». Empty groups are dropped.
 */
export function ownerGroups<T extends { owners: number[] }>(
  items: T[],
  members: { id: number | null; name: string; color: string }[],
): OwnerGroup<T>[] {
  const groups = new Map<string, OwnerGroup<T>>();
  for (const m of members) groups.set(String(m.id), { key: String(m.id), label: m.name, color: m.color, items: [] });
  for (const it of items) {
    const key = it.owners.length ? it.owners.join("+") : "aucun";
    if (!groups.has(key)) {
      const names = members.filter((m) => it.owners.includes(m.id!)).map((m) => m.name);
      const label = names.length ? names.join(" et ") : "Sans titulaire";
      groups.set(key, { key, label, color: null, items: [] });
    }
    groups.get(key)!.items.push(it);
  }
  return [...groups.values()].filter((g) => g.items.length);
}
