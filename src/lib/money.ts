// Money is integer cents everywhere; these helpers are the only place it becomes text.

const eur = new Intl.NumberFormat("fr-FR", { style: "currency", currency: "EUR" });
const eurSigned = new Intl.NumberFormat("fr-FR", { style: "currency", currency: "EUR", signDisplay: "exceptZero" });
const pctSigned = new Intl.NumberFormat("fr-FR", {
  style: "percent",
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

/** Same cap as the Rust side (db::MAX_CENTS): 100 milliards €, so every sum stays an exact integer. */
export const MAX_CENTS = 10_000_000_000_000;

export type MoneyParts = { main: string; tail: string };

/** Checks cents and folds −0 (e.g. `-debt` with no debt) into 0, so nothing prints « −0,00 € ». */
function assertCents(cents: number): number {
  if (!Number.isSafeInteger(cents)) throw new TypeError(`montant en centimes attendu, reçu ${cents}`);
  return cents + 0;
}

/** Typographic minus (U+2212) instead of the hyphen Intl emits. */
const fixMinus = (s: string) => s.replace(/-/g, "−");

/** 123456 → "1 234,56 €" (narrow no-break space thousands, comma decimal, € suffix). */
export function formatCents(cents: number, signed = false): string {
  cents = assertCents(cents);
  return fixMinus((signed ? eurSigned : eur).format(cents / 100));
}

/** Splits "1 234,56 €" into main "1 234" and tail ",56 €" for the « centimes en retrait » display. */
export function moneyParts(cents: number, signed = false): MoneyParts {
  cents = assertCents(cents);
  let main = "";
  let tail = "";
  let inTail = false;
  for (const p of (signed ? eurSigned : eur).formatToParts(cents / 100)) {
    if (p.type === "decimal") inTail = true;
    if (inTail) tail += p.value;
    else main += p.value;
  }
  return { main: fixMinus(main), tail };
}

/** 0.021 → "+2,1 %" */
export function formatPercent(ratio: number): string {
  return fixMinus(pctSigned.format(ratio));
}

const eurWhole = new Intl.NumberFormat("fr-FR", { style: "currency", currency: "EUR", maximumFractionDigits: 0 });

/** 2295000 → "22 950 €" (ceilings, round figures). */
export function formatEurosWhole(cents: number): string {
  cents = assertCents(cents);
  return fixMinus(eurWhole.format(cents / 100));
}

/**
 * Typed amount → integer cents, or a French message saying what is wrong with it.
 * Accepts "1234,5", "1 234,50", "1234.50", "1.234,56", "1,234.56", "1 234 €", "-12" / "−12";
 * spaces may be any Unicode space and must group digits by three. Also reads a rate typed in percent
 * as basis points ("3,45" → 345).
 */
export function readAmount(text: string): { cents: number } | { error: string } {
  const example = "Exemple : 1 234,50";
  let s = text.replace(/\s+/g, " ").trim().replace(/\s*€$/, "").replace(/^[−–]/, "-");
  if (!s) return { error: `Montant vide. ${example}` };
  if (/[^\d\s.,-]/.test(s)) return { error: `Seuls les chiffres, la virgule et l'espace sont acceptés. ${example}` };
  const neg = s.startsWith("-");
  if (neg) s = s.slice(1).trim();
  // Both separators: the last one is the decimal mark, the other groups thousands ("1.234,56", "1,234.56").
  const dot = s.lastIndexOf("."), comma = s.lastIndexOf(",");
  if (dot >= 0 && comma >= 0) s = (dot < comma ? s.replace(/\./g, " ") : s.replace(/,/g, " ").replace(".", ","));
  else if ((s.match(/\./g) ?? []).length > 1) s = s.replace(/\./g, " "); // "1.234.567"
  const m = /^([\d ]+)(?:[.,](\d*))?$/.exec(s);
  if (!m || !m[2]?.length && /[.,]/.test(s)) return { error: `Montant non reconnu. ${example}` };
  const int = m[1].trim();
  if (!/^\d+$|^\d{1,3}( \d{3})+$/.test(int))
    return { error: "Espace mal placé : les chiffres se groupent par trois. Exemple : 1 234 567" };
  if ((m[2] ?? "").length > 2) return { error: `Deux chiffres au plus après la virgule. ${example}` };
  const cents = Number(int.replace(/ /g, "")) * 100 + Number((m[2] ?? "").padEnd(2, "0"));
  if (cents > MAX_CENTS) return { error: "Montant trop grand : 100 milliards d'euros au plus." };
  return { cents: neg ? -cents : cents };
}

/** readAmount's value, or null when the text is not an amount. */
export function parseCents(text: string): number | null {
  const r = readAmount(text);
  return "cents" in r ? r.cents : null;
}

/** readAmount's message, or "" for a readable amount. */
export function amountError(text: string): string {
  const r = readAmount(text);
  return "error" in r ? r.error : "";
}

const plain = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** Cents → the form an amount field shows and parseCents reads back: 123456 → "1 234,56". */
export function centsToInput(cents: number): string {
  cents = assertCents(cents);
  return plain.format(cents / 100);
}

const eurCompact = new Intl.NumberFormat("fr-FR", {
  style: "currency",
  currency: "EUR",
  notation: "compact",
  minimumFractionDigits: 0, // explicit: engines disagree on the default with compact currency
  maximumFractionDigits: 1,
});
const eurCompactSigned = new Intl.NumberFormat("fr-FR", {
  style: "currency",
  currency: "EUR",
  notation: "compact",
  minimumFractionDigits: 0, // explicit: engines disagree on the default with compact currency
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

/** Chart axes and cell labels: 1234567 → "12,3 k €"; the exact amount stays in tooltips and tables. */
export function formatCentsCompact(cents: number, signed = false): string {
  cents = assertCents(cents);
  return fixMinus((signed ? eurCompactSigned : eurCompact).format(cents / 100));
}
