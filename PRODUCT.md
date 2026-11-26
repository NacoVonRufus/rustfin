# Product

> Product brief written at the start of the project. Facts marked **(inferred)** were design
> assumptions, not user research.

## Platform

web

Rendered in the Tauri 2 webview as a desktop window: designed for ≥ 1100 px wide, must stay usable at 900 px.
Not a mobile or browser-hosted product.

## Stack

Decided by the owner:

- **Shell:** Tauri 2.
- **Backend:** Rust, `rusqlite` (bundled SQLite), `serde`, `chrono`.
- **Frontend:** Svelte 5 + TypeScript + Vite.
- **Charts:** Apache ECharts.
- **Storage:** one local SQLite file. Money stored as **integer cents**, never floats.

## Users

- **Primary: the family's money manager.** The person who handles the household finances, not a finance
  professional. At the start of each month they open RustFin2 with their bank apps open on the side,
  update every balance, and want to be done in **under 10 minutes**.
- **Secondary: the partner.** Looks at the dashboard together with the primary user, usually on the same
  screen (inferred), to understand where the family stands. Reads but rarely enters data (inferred).
- Children are **family members whose accounts are tracked**, not users of the app (inferred).

## Product Purpose

A local desktop app to follow, **once a month**, the whole wealth of **one family**: every member, every
account, every savings product, real estate and home loans. It answers one question:

> *"Where are we this month, how did we move, and where is our money?"*

Core jobs:

1. **Set up the family once, very quickly:** members, accounts, products, property, loans.
2. **Enter month-end balances fast:** start from last month's values, change only what moved.
3. **Understand:** net worth trend, allocation, who holds what, month-over-month changes, loan vs property
   equity, and how full the regulated savings accounts are.

Success means the monthly ritual takes under 10 minutes, and the family *wants* to come back to look at it.

## Positioning

- Built around the **French savings landscape** (Livret A, LDDS, LEP, PEA, assurance-vie, PER, PEE…) and its
  regulated ceilings, not a generic multi-currency budgeting tool.
- Built around the **monthly ritual**, not daily transaction tracking: one snapshot per month (inferred: no
  transaction-level import or categorisation).
- **Private by design:** no account, no telemetry. Data leaves the PC only if the owner turns on sync to
  their own Cloudflare R2 bucket (opt-in, off by default).
- Beautiful enough that the family *wants* to look at it together.

## Operating Context

- Monthly session at the start of the month, bank apps / websites open beside RustFin2; balances are read
  off those and typed in manually. Automatic bank import (DSP2/APIs) is out of scope.
- The reference date for a monthly entry is the **month-end balance** of the previous month (inferred from
  "month-end balances" + "start of each month").
- One family per data file (inferred). Backup = copying the SQLite file, plus automatic copies at start-up.
- Several devices (and both partners) can share the same data through optional R2 sync: automatic, with
  concurrent edits merged row by row (same field changed on both sides: last device to sync wins). No user
  login: whoever holds the R2 keys has access.

## Capabilities and Constraints

### Domain model (France)

- **Members:** adults and children. An account has **one or several owners** (joint accounts).
- **Account types:** compte courant, Livret A, LDDS, LEP, Livret Jeune, PEL, CEL, PEA, PEA-PME, CTO,
  assurance-vie (several supports: fonds euros, UC), PER, PEE / PERCOL (several funds), crypto, autre.
- **Regulated ceilings:** Livret A 22 950 €, LDDS 12 000 €, LEP 10 000 €, PEA 150 000 € **(on deposits, not
  on market value)**.
  - Inferred: ceilings change by law over time and should be data, not hard-coded constants.
  - Inferred: PEA fill level needs cumulative deposits tracked separately from the monthly value.
  - Open: ceilings for Livret Jeune, PEL, CEL and PEA-PME are not specified in the brief.
- **Real estate:** one or more properties, valuation entered over time.
- **Home loans:** principal, rate, duration, start date, insurance → outstanding capital over time.
  - Open: whether outstanding capital is computed from an amortisation schedule, entered by hand, or both
    (computed with manual override is the inferred default).
- **Multi-support envelopes** (assurance-vie, PEE/PERCOL): value per support/fund, rolled up to the envelope.

### Hard constraints

- Local-first, no account, no telemetry. All data in **one SQLite file** the user can back up; cloud sync
  goes only to the owner's own R2 bucket, never to a RustFin service, and the app works fully without it.
- UI language **French only**. Amounts formatted `1 234,56 €` (narrow no-break space thousands separator
  inferred, comma decimal, € suffix). Dates formatted `mars 2026`.
- Currency: euro only (inferred).

### Explicitly undecided

- Tax computation, performance/return metrics (TWR, IRR), and forecasting: not in the brief; treat as out
  of scope until asked (inferred).
- How "who holds what" splits a joint account between owners (equal split inferred, open).
- Whether historical months can be edited after the fact (inferred: yes, any past month is editable).

## Brand Commitments

- Product name: **RustFin** (renamed from RustFin2 at step 07; the data folder keeps the id `com.rustfin2.app`).
- Voice: plain French for a non-professional; no jargon beyond the official product names (inferred).
- No logo or visual assets exist yet. Visual direction is deliberately deferred to step 03 (DESIGN.md).

## Evidence on Hand

- No real data, screenshots, testimonials or assets exist in the repository. Future work must not invent
  balances presented as real; demo data, if any, must be clearly fictional (inferred).

## Product Principles

1. **The monthly ritual is the product.** Every screen is judged by whether it keeps the monthly update
   under 10 minutes: carry forward last month, touch only what moved.
2. **One family, whole picture.** Accounts, envelopes, property and loans roll up to a single net worth,
   always attributable to who holds it.
3. **French savings are first-class.** Product types, ceilings and terminology follow French reality, not a
   generic abstraction.
4. **Private by default, portable by file.** Nothing leaves the machine unless the owner turns on sync to
   their own bucket; the user owns one file they can copy.
5. **Worth looking at together.** Understanding (trend, allocation, changes) is as important as entry; the
   dashboard is shared viewing, not an accounting ledger.

## Accessibility & Inclusion

- **WCAG AA** contrast.
- **Full keyboard use**, critical for fast monthly entry (tab through balances, inferred).
- **Every chart has a table alternative.**
- Usable at 900 px window width.
