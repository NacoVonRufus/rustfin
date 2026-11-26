// Self-check for src/lib/money.ts. Run: npm run test:money (Node ≥ 22.18 strips TS types natively).
import assert from "node:assert/strict";
import { parseMonthFr, parseDateFr, isoToFr } from "../src/lib/dates.ts";
import { entryWarnings, ownerGroups } from "../src/lib/entry.ts";
import { cagr, checkLoan, emptyLoan, loanDraft, loanStats, loanYears, monthsBetween, toLoan } from "../src/lib/realty.ts";
import { formatCents, moneyParts, formatPercent, parseCents, amountError, centsToInput, formatEurosWhole, formatCentsCompact } from "../src/lib/money.ts";

const NNBSP = " ";
const NBSP = " ";
assert.equal(formatCents(123456), `1${NNBSP}234,56${NBSP}€`);
assert.equal(formatCents(0), `0,00${NBSP}€`);
assert.equal(formatCents(-5), `−0,05${NBSP}€`);
assert.equal(formatCents(124000, true), `+1${NNBSP}240,00${NBSP}€`);
assert.equal(formatCents(-123456789, true), `−1${NNBSP}234${NNBSP}567,89${NBSP}€`);
assert.deepEqual(moneyParts(24831542), { main: `248${NNBSP}315`, tail: `,42${NBSP}€` });
assert.equal(formatPercent(0.021), `+2,1${NBSP}%`);
assert.equal(formatPercent(-0.0064), `−0,6${NBSP}%`);
assert.throws(() => formatCents(12.5));
// parseCents: the shared amount parser behind every amount field.
assert.equal(parseCents("1234,5"), 123450);
assert.equal(parseCents("1 234,50"), 123450);
assert.equal(parseCents("1234.50"), 123450);
assert.equal(parseCents(`1${NNBSP}234,56${NBSP}€`), 123456);
assert.equal(parseCents(" 0 "), 0);
assert.equal(parseCents("−12"), -1200);
assert.equal(parseCents("3,45"), 345); // rate in % → basis points
for (const bad of ["", "abc", "12,345", "12,", ",5", "1e5", "--1", "12 34", "1 2345", "1.234,5.6", "1,2,3"]) assert.equal(parseCents(bad), null, bad);
assert.equal(formatCents(-0), `0,00${NBSP}€`, "no negative zero");
assert.equal(moneyParts(-0).main, "0");
// Bank apps write thousands with dots or commas too.
assert.equal(parseCents("1.234,56"), 123456);
assert.equal(parseCents("1,234.56"), 123456);
assert.equal(parseCents("1.234.567"), 123456700);
assert.equal(parseCents("-1 500,5"), -150050);
assert.equal(parseCents("10 000 000,00 €"), 1000000000); // 10 M€
assert.equal(parseCents("1 234 567"), 123456700);
// Each mistake gets its own French message.
assert.match(amountError("12 34"), /groupent par trois/);
assert.match(amountError("abc"), /Seuls les chiffres/);
assert.match(amountError("12,345"), /Deux chiffres au plus/);
assert.match(amountError(""), /vide/);
assert.match(amountError("99999999999999999"), /trop grand/);
assert.equal(amountError("1 234,50"), "");
for (const c of [0, 5, 123456, -9900]) assert.equal(parseCents(centsToInput(c)), c);
assert.equal(centsToInput(123456), `1${NNBSP}234,56`);
assert.equal(formatEurosWhole(2295000), `22${NNBSP}950${NBSP}€`);
// dates.ts: typed French months/dates for the setup wizard.
assert.equal(parseMonthFr("06/2019"), "2019-06");
assert.equal(parseMonthFr("6 2019"), "2019-06");
assert.equal(parseMonthFr("2019-06"), "2019-06");
assert.equal(parseMonthFr("13/2019"), null);
assert.equal(parseMonthFr("062019"), null);
assert.equal(parseDateFr("15/06/2019"), "2019-06-15");
assert.equal(parseDateFr("1.6.2019"), "2019-06-01");
assert.equal(parseDateFr("2019-06-15"), "2019-06-15");
assert.equal(parseDateFr("31/02/2020"), null);
assert.equal(isoToFr("2019-06-15"), "15/06/2019");
// entry.ts: warnings of the monthly grid (never blocking).
assert.deepEqual(entryWarnings(100000, null, 0, null), [], "empty cell: no warning");
assert.deepEqual(entryWarnings(100000, 149999, 149999, null), [], "+49,9 %: fine");
assert.deepEqual(entryWarnings(100000, 151000, 151000, null), [`+51,0${NBSP}% en un mois : vérifiez le montant.`]);
assert.deepEqual(entryWarnings(100000, 40000, 40000, null), [`−60,0${NBSP}% en un mois : vérifiez le montant.`]);
assert.deepEqual(entryWarnings(null, 5000000, 5000000, null), [], "no previous month: no change warning");
assert.deepEqual(entryWarnings(2290000, 2295000, 2295000, 2295000), [], "at the Livret A ceiling: fine");
assert.deepEqual(entryWarnings(2290000, 2300000, 2300000, 2295000), [`Au-dessus du plafond de 22${NNBSP}950${NBSP}€.`]);
const members = [{ id: 1, name: "Claire", color: "#000" }, { id: 2, name: "Thomas", color: "#111" }];
const g = ownerGroups([{ owners: [2] }, { owners: [1, 2] }, { owners: [1] }, { owners: [] }], members);
assert.deepEqual(g.map((x) => [x.label, x.items.length]), [["Claire", 1], ["Thomas", 1], ["Claire et Thomas", 1], ["Sans titulaire", 1]]);
// Compact amounts for chart axes and heatmap cells.
assert.equal(formatCentsCompact(1234567), `12,3${NBSP}k${NBSP}€`);
assert.equal(formatCentsCompact(-45000, true), `−450${NBSP}€`);
assert.equal(formatCentsCompact(123456789, true), `+1,2${NBSP}M${NBSP}€`);
assert.equal(formatCentsCompact(0, true), `0${NBSP}€`);

// realty: loan drafts and indicators.
{
  const loan = { id: 1, property_id: null, label: "Prêt", principal_cents: 30000, annual_rate_bp: 0, months: 3, start_month: "2025-11", insurance_cents_per_month: 500 };
  const rows = [
    { month: "2025-12", payment_cents: 10000, interest_cents: 100, principal_cents: 9900, outstanding_cents: 20100 },
    { month: "2026-01", payment_cents: 10000, interest_cents: 60, principal_cents: 9940, outstanding_cents: 10160 },
    { month: "2026-02", payment_cents: 10180, interest_cents: 20, principal_cents: 10160, outstanding_cents: 0 },
  ];
  const s = { payment_cents: 10000, insurance_cents: 500, rows };
  const st = loanStats(loan, s, "2026-01");
  assert.equal(st.paidCount, 2);
  assert.equal(st.outstanding, 10160);
  assert.equal(st.interestPaid + st.interestLeft, 180);
  assert.equal(st.interestLeft, 20);
  assert.equal(st.insuranceTotal, 1500);
  assert.equal(st.insuranceLeft, 500);
  assert.equal(st.cost, 1680);
  assert.equal(st.monthlyWithInsurance, 10500);
  assert.equal(st.end, "2026-02");
  // Before disbursement nothing is owed or repaid.
  const before = loanStats(loan, s, "2025-10");
  assert.equal(before.outstanding, 0);
  assert.equal(before.repaid, 0);
  // Disbursed, first instalment not due yet: the whole principal is owed.
  assert.equal(loanStats(loan, s, "2025-11").outstanding, 30000);
  assert.deepEqual(loanYears(loan, s), [
    { year: "2025", capital: 9900, interest: 100, insurance: 500 },
    { year: "2026", capital: 20100, interest: 80, insurance: 1000 },
  ]);
  // Draft round trip, with the insurance now editable.
  const d = loanDraft({ ...loan, months: 246, annual_rate_bp: 145, insurance_cents_per_month: 3200 });
  assert.equal(d.years, "20,5");
  assert.equal(d.rate, "1,45");
  assert.equal(toLoan(d).months, 246);
  assert.equal(toLoan(d).insurance_cents_per_month, 3200);
  assert.equal(toLoan({ ...d, insurance: "" }).insurance_cents_per_month, 0);
  assert.equal(toLoan({ ...d, insurance: "abc" }), null);
  assert.ok(checkLoan({ ...d, insurance: "-5" })["pret-assurance"]);
  assert.deepEqual(checkLoan(d), {});
  assert.ok(checkLoan(emptyLoan())["pret-montant"]);
  assert.equal(monthsBetween("2019-06-15", "2026-10"), 88);
  assert.ok(Math.abs(cagr(10000, 12100, 24) - 0.1) < 1e-12);
  assert.equal(cagr(10000, 12100, 6), null);
}

console.log("money: ok");
