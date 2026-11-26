import type { IconName } from "$lib/components/Icon.svelte";

export type Section = { href: string; label: string; icon: IconName };

export const sections: Section[] = [
  { href: "/", label: "Tableau de bord", icon: "dashboard" },
  { href: "/saisie", label: "Saisie du mois", icon: "entry" },
  { href: "/comptes", label: "Comptes", icon: "accounts" },
  { href: "/immobilier", label: "Immobilier & prêts", icon: "property" },
  { href: "/famille", label: "Famille", icon: "family" },
];

export const settings: Section = { href: "/parametres", label: "Paramètres", icon: "settings" };

export const sectionFor = (path: string) =>
  [...sections, settings].find((s) => (s.href === "/" ? path === "/" : path.startsWith(s.href)));

/** The month being entered: the previous calendar month (balances are read at month end). */
export function openMonth(today = new Date()): string {
  const d = new Date(today.getFullYear(), today.getMonth() - 1, 1);
  return new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" }).format(d);
}

/** Same month as openMonth, as the 'YYYY-MM' key the backend stores. */
export function openMonthKey(today = new Date()): string {
  const d = new Date(today.getFullYear(), today.getMonth() - 1, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** "2026-09", -1 → "2026-08". */
export function shiftMonth(key: string, n: number): string {
  const [y, m] = key.split("-").map(Number);
  const d = new Date(y, m - 1 + n, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** "2026-09" → "septembre 2026". */
export function monthLabel(key: string): string {
  const [y, m] = key.split("-").map(Number);
  return new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" }).format(new Date(y, m - 1, 1));
}
