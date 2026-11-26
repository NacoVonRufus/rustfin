// Properties and loans: the drafts behind their forms (wizard and Immobilier page) and the indicators
// derived from an amortisation schedule. No Tauri import here, so scripts/money.test.mjs can run it.
import type { Id, Loan, Property, Schedule, Valuation } from "$lib/api";
import { amountError, centsToInput, parseCents } from "./money.ts";
import { isoToFr, parseDateFr, parseMonthFr } from "./dates.ts";

export type PropertyDraft = { id: Id; label: string; price: string; date: string; share: string; estimate: string; growth: string };
export type LoanDraft = {
  id: Id;
  propertyId: Id;
  label: string;
  amount: string;
  rate: string;
  years: string;
  start: string;
  insurance: string;
};

export const emptyProperty = (): PropertyDraft => ({ id: null, label: "", price: "", date: "", share: "100", estimate: "", growth: "" });
export const emptyLoan = (propertyId: Id = null): LoanDraft => ({
  id: null, propertyId, label: "Prêt immobilier", amount: "", rate: "", years: "", start: "", insurance: "",
});

/** "1,50" → "1,5", "2,00" → "2": rates and growth read better without trailing zeros. */
const pct = (bp: number) => centsToInput(bp).replace(/,?0+$/, "");

export function propertyDraft(p: Property, valuations: Valuation[], month: string): PropertyDraft {
  const v = valuations.find((v) => v.property_id === p.id && v.month === month);
  return {
    id: p.id, label: p.label, price: centsToInput(p.purchase_price_cents), date: isoToFr(p.purchase_date),
    share: String(p.share_pct), estimate: v ? centsToInput(v.value_cents) : "", growth: p.annual_growth_bp ? pct(p.annual_growth_bp) : "",
  };
}

export const loanDraft = (l: Loan): LoanDraft => ({
  id: l.id, propertyId: l.property_id, label: l.label, amount: centsToInput(l.principal_cents), rate: pct(l.annual_rate_bp),
  years: String(l.months / 12).replace(".", ","), start: isoToFr(l.start_month),
  insurance: l.insurance_cents_per_month ? centsToInput(l.insurance_cents_per_month) : "",
});

export const propertyFilled = (p: PropertyDraft) => !!(p.label.trim() || p.price.trim() || p.estimate.trim() || p.date.trim());
export const loanFilled = (l: LoanDraft) => !!(l.amount.trim() || l.rate.trim() || l.years.trim() || l.start.trim());

// Empty means a flat value; a trailing « % » is what people naturally type.
const growthBp = (p: PropertyDraft) => (p.growth.trim() ? parseCents(p.growth.replace(/\s*%\s*$/, "")) : 0);
const months = (l: LoanDraft) => Math.round(Number(l.years.replace(",", ".")) * 12);

function checkAmount(text: string, id: string, err: Record<string, string>) {
  if (!text.trim()) return;
  const c = parseCents(text);
  if (c === null) err[id] = amountError(text);
  else if (c < 0) err[id] = "Le montant doit être positif.";
}

/** Error messages keyed by field id (PropertyForm ids); empty when the draft can be saved. */
export function checkProperty(p: PropertyDraft): Record<string, string> {
  const err: Record<string, string> = {};
  if (!p.label.trim()) err["bien-nom"] = "Nommez le bien, par exemple « Résidence principale ».";
  if (!p.price.trim()) err["bien-prix"] = "Indiquez le prix d'achat.";
  else checkAmount(p.price, "bien-prix", err);
  if (!parseDateFr(p.date)) err["bien-date"] = "Une date au format jj/mm/aaaa, par exemple 15/06/2019.";
  const share = Number(p.share);
  if (!(Number.isInteger(share) && share >= 1 && share <= 100)) err["bien-part"] = "Un pourcentage entre 1 et 100.";
  checkAmount(p.estimate, "bien-estimation", err);
  const g = growthBp(p);
  if (g === null || Math.abs(g) > 2000) err["bien-valorisation"] = "Un pourcentage par an entre −20 et 20, par exemple 1,5.";
  return err;
}

export function checkLoan(l: LoanDraft): Record<string, string> {
  const err: Record<string, string> = {};
  if (!l.label.trim()) err["pret-nom"] = "Nommez le prêt, par exemple « Prêt immobilier ».";
  const c = parseCents(l.amount);
  if (c === null || c <= 0) err["pret-montant"] = "Indiquez le montant emprunté, par exemple 250 000.";
  const bp = parseCents(l.rate);
  if (bp === null || bp < 0 || bp > 2000) err["pret-taux"] = "Un taux annuel en %, par exemple 3,45.";
  const n = months(l);
  if (!(n >= 1 && n <= 600)) err["pret-duree"] = "Une durée en années, entre 1 et 50.";
  if (!parseMonthFr(l.start)) err["pret-debut"] = "Un mois au format mm/aaaa, par exemple 06/2019.";
  checkAmount(l.insurance, "pret-assurance", err);
  return err;
}

/** Valid property draft → the row to save (call checkProperty first). */
export const toProperty = (p: PropertyDraft): Property => ({
  id: p.id, label: p.label.trim(), purchase_price_cents: parseCents(p.price)!, purchase_date: parseDateFr(p.date)!,
  share_pct: Number(p.share), annual_growth_bp: growthBp(p)!,
});

/** The loan as typed, or null while a field is missing or unreadable (also drives the live instalment). */
export function toLoan(l: LoanDraft): Loan | null {
  const principal = parseCents(l.amount);
  const bp = parseCents(l.rate); // a rate in % with 2 decimals is basis points
  const n = months(l);
  const start = parseMonthFr(l.start);
  const insurance = l.insurance.trim() ? parseCents(l.insurance) : 0;
  if (principal === null || principal <= 0 || bp === null || bp < 0 || !(n >= 1 && n <= 600) || !start) return null;
  if (insurance === null || insurance < 0) return null;
  return {
    id: l.id, property_id: l.propertyId, label: l.label.trim() || "Prêt", principal_cents: principal, annual_rate_bp: bp,
    months: n, start_month: start, insurance_cents_per_month: insurance,
  };
}

// ---------- indicators ----------

export type LoanStats = {
  /** Instalments due up to and including `month`. */
  paidCount: number;
  count: number;
  outstanding: number;
  /** Share of the principal already repaid, 0..1. */
  repaid: number;
  interestPaid: number;
  interestLeft: number;
  insuranceTotal: number;
  insuranceLeft: number;
  /** Interest + insurance over the whole loan. */
  cost: number;
  monthlyWithInsurance: number;
  end: string;
};

export function loanStats(l: Loan, s: Schedule, month: string): LoanStats {
  const paid = s.rows.filter((r) => r.month <= month);
  const left = s.rows.length - paid.length;
  const sum = (rows: typeof s.rows) => rows.reduce((t, r) => t + r.interest_cents, 0);
  const interestPaid = sum(paid);
  const interestLeft = sum(s.rows) - interestPaid;
  // Before the first instalment the whole principal is owed.
  const outstanding = paid.at(-1)?.outstanding_cents ?? (month < l.start_month ? 0 : l.principal_cents);
  const insuranceTotal = l.insurance_cents_per_month * s.rows.length;
  return {
    paidCount: paid.length,
    count: s.rows.length,
    outstanding,
    repaid: l.principal_cents && month >= l.start_month ? (l.principal_cents - outstanding) / l.principal_cents : 0,
    interestPaid,
    interestLeft,
    insuranceTotal,
    insuranceLeft: l.insurance_cents_per_month * left,
    cost: interestPaid + interestLeft + insuranceTotal,
    monthlyWithInsurance: s.payment_cents + l.insurance_cents_per_month,
    end: s.rows.at(-1)?.month ?? l.start_month,
  };
}

/** Per calendar year: capital, interest and insurance paid. */
export function loanYears(l: Loan, s: Schedule) {
  const years = new Map<string, { year: string; capital: number; interest: number; insurance: number }>();
  for (const r of s.rows) {
    const y = r.month.slice(0, 4);
    const a = years.get(y) ?? { year: y, capital: 0, interest: 0, insurance: 0 };
    a.capital += r.principal_cents;
    a.interest += r.interest_cents;
    a.insurance += l.insurance_cents_per_month;
    years.set(y, a);
  }
  return [...years.values()];
}

/** Compound annual growth between two values `months` apart; null when it can't be computed. */
export const cagr = (from: number, to: number, months: number) =>
  from > 0 && to > 0 && months >= 12 ? (to / from) ** (12 / months) - 1 : null;

/** Months between two "YYYY-MM…" keys. */
export const monthsBetween = (a: string, b: string) =>
  (Number(b.slice(0, 4)) - Number(a.slice(0, 4))) * 12 + Number(b.slice(5, 7)) - Number(a.slice(5, 7));
