// Typed calls to the Tauri commands in src-tauri/src/lib.rs. Errors arrive as French strings.
import { invoke } from "@tauri-apps/api/core";

export type Id = number | null;
/** Cloudflare R2 bucket the DB is synced to. secret_key always comes back empty. */
export type SyncConfig = { endpoint: string; bucket: string; access_key: string; secret_key: string };
/** Emitted by the sync thread (« sync » event) after each run. */
export type SyncEvent = { ok: boolean; pulled: boolean; error: string | null };
export type Family = { id: Id; name: string; is_demo?: boolean };
export type Member = { id: Id; name: string; birth_year: number | null; color: string };
export type Account = {
  id: Id;
  kind: string;
  label: string;
  institution: string;
  opened_on: string;
  closed_on: string | null;
  owners: number[];
};
export type Holding = { id: Id; account_id: number; label: string; asset_class: string };
export type Snapshot = {
  holding_id: number;
  month: string;
  balance_cents: number;
  units_milli: number | null;
  /** false = copied from the previous month, still to be checked. */
  confirmed: boolean;
};
export type EntryRow = {
  holding_id: number;
  holding_label: string;
  account_id: number;
  account_label: string;
  kind: string;
  owners: number[];
  holding_count: number;
  prev_cents: number | null;
  cents: number | null;
  confirmed: boolean;
  ceiling_cents: number | null;
  /** Investment account: the grid asks for its « total versé » (account-level, same on every holding row). */
  tracks_deposits: boolean;
  deposits_cents: number | null;
  /** Carried forward from before the month; null if never entered. */
  prev_deposits_cents: number | null;
};
/** Cumulative net amount paid into an account up to the end of `month`. */
export type Deposit = { account_id: number; month: string; total_cents: number };
export type Note = { month: string; text: string };
/** How a month's value is known: entered, straight line between two estimates, growth rate, or carried flat. */
export type ValuationOrigin = "estimee" | "interpolee" | "projetee" | "reportee";
export type ValuationPoint = { month: string; value_cents: number; origin: ValuationOrigin };
export type ScheduleRow = {
  month: string;
  payment_cents: number;
  interest_cents: number;
  principal_cents: number;
  outstanding_cents: number;
};
export type Schedule = { payment_cents: number; insurance_cents: number; rows: ScheduleRow[] };
export type Property = { id: Id; label: string; purchase_price_cents: number; purchase_date: string; share_pct: number; annual_growth_bp: number };
export type Valuation = { property_id: number; month: string; value_cents: number };
export type Loan = {
  id: Id;
  property_id: number | null;
  label: string;
  principal_cents: number;
  annual_rate_bp: number;
  months: number;
  start_month: string;
  insurance_cents_per_month: number;
};
export type Preset = {
  kind: string;
  label: string;
  default_asset_class: string;
  ceiling_cents: number | null;
  multi_holding: boolean;
  tracks_deposits: boolean;
};
export type NetWorthPoint = {
  month: string;
  financial_cents: number;
  property_cents: number;
  debt_cents: number;
  net_cents: number;
};
export type Summary = {
  month: string | null;
  net_worth: NetWorthPoint | null;
  mom_cents: number;
  ytd_cents: number;
  member_count: number;
  account_count: number;
  property_count: number;
  loan_count: number;
};
export type Node = { level: string; id: Id; label: string; value_cents: number; children: Node[] };
export type Labelled = { key: string; label: string };
export type Matrix = {
  rows: Labelled[];
  cols: Labelled[];
  /** cells[row][col], cents. */
  cells: number[][];
  row_totals: number[];
  col_totals: number[];
};
export type DashPoint = {
  month: string;
  financial_cents: number;
  property_cents: number;
  debt_cents: number;
  net_cents: number;
  mom_cents: number | null;
  ytd_cents: number | null;
  /** 0..1, livrets/PEL/CEL filled against their ceilings; null without such an account. */
  regulated_fill: number | null;
  /** Cents per asset class, order of Dashboard.classes. */
  classes: number[];
  /** Value of the accounts whose « total versé » is known at this month, and that total. */
  invested_value_cents: number;
  invested_cents: number;
};
export type Investment = {
  account_id: number;
  label: string;
  kind: string;
  value_cents: number;
  deposits_cents: number;
  gain_cents: number;
  /** gain / deposits; null when nothing was paid in. */
  gain_ratio: number | null;
};
export type CellAccount = { member_id: number; kind: string; account_id: number; label: string; cents: number };
export type EquityPoint = { month: string; value_cents: number; outstanding_cents: number; equity_cents: number; projected: boolean };
export type PropertyEquity = { property_id: number; label: string; points: EquityPoint[] };
export type CeilingFill = {
  account_id: number;
  label: string;
  kind: string;
  balance_cents: number;
  ceiling_cents: number;
  remaining_cents: number;
  fill_ratio: number;
};
export type Dashboard = {
  month: string | null;
  member_id: number | null;
  classes: Labelled[];
  series: DashPoint[];
  matrix: Matrix | null;
  cell_accounts: CellAccount[];
  deltas: Matrix | null;
  tree: Node | null;
  equity: PropertyEquity[];
  ceilings: CeilingFill[];
  /** The 12 months after `month`, trend + seasonality; empty with fewer than 3 months of data. */
  forecast: NetWorthPoint[];
  investments: Investment[];
};
export type Table = "family" | "member" | "account" | "holding" | "property" | "loan";

export const api = {
  listPresets: () => invoke<Preset[]>("list_presets"),
  getFamily: () => invoke<Family | null>("get_family"),
  saveFamily: (family: Family) => invoke<number>("save_family", { family }),
  listMembers: () => invoke<Member[]>("list_members"),
  saveMember: (member: Member) => invoke<number>("save_member", { member }),
  listAccounts: () => invoke<Account[]>("list_accounts"),
  saveAccount: (account: Account) => invoke<number>("save_account", { account }),
  reorderAccounts: (ids: number[]) => invoke<void>("reorder_accounts", { ids }),
  listHoldings: () => invoke<Holding[]>("list_holdings"),
  saveHolding: (holding: Holding) => invoke<number>("save_holding", { holding }),
  listSnapshots: () => invoke<Snapshot[]>("list_snapshots"),
  saveSnapshot: (snapshot: Snapshot) => invoke<void>("save_snapshot", { snapshot }),
  deleteSnapshot: (holdingId: number, month: string) => invoke<void>("delete_snapshot", { holdingId, month }),
  saveDeposit: (deposit: Deposit) => invoke<void>("save_deposit", { deposit }),
  deleteDeposit: (accountId: number, month: string) => invoke<void>("delete_deposit", { accountId, month }),
  listNotes: () => invoke<Note[]>("list_notes"),
  saveNote: (month: string, text: string) => invoke<void>("save_note", { month, text }),
  entryGrid: (month: string) => invoke<EntryRow[]>("entry_grid", { month }),
  copyPreviousMonth: (month: string) => invoke<number>("copy_previous_month", { month }),
  listProperties: () => invoke<Property[]>("list_properties"),
  saveProperty: (property: Property) => invoke<number>("save_property", { property }),
  listValuations: () => invoke<Valuation[]>("list_valuations"),
  saveValuation: (valuation: Valuation) => invoke<void>("save_valuation", { valuation }),
  deleteValuation: (propertyId: number, month: string) => invoke<void>("delete_valuation", { propertyId, month }),
  valuationTimeline: (propertyId: number, month: string, months?: number) =>
    invoke<ValuationPoint[]>("valuation_timeline", { propertyId, month, months }),
  propertyEquitySeries: () => invoke<PropertyEquity[]>("property_equity_series"),
  amortizationSchedule: (loanId: number) => invoke<Schedule>("amortization_schedule", { loanId }),
  listLoans: () => invoke<Loan[]>("list_loans"),
  saveLoan: (loan: Loan) => invoke<number>("save_loan", { loan }),
  loanPayment: (loan: Loan) => invoke<number>("loan_payment", { loan }),
  deleteRow: (table: Table, id: number) => invoke<void>("delete_row", { table, id }),
  loadDemo: (endMonth: string) => invoke<void>("load_demo", { endMonth }),
  removeDemo: () => invoke<void>("remove_demo"),
  dashboardSummary: (month?: string) => invoke<Summary>("dashboard_summary", { month }),
  netWorthSeries: () => invoke<NetWorthPoint[]>("net_worth_series"),
  allocationTree: (month?: string) => invoke<Node | null>("allocation_tree", { month }),
  /** member: one member's view (no property or loan), else the family; months: window, else all. */
  dataPath: () => invoke<string>("data_path"),
  syncConfigGet: () => invoke<SyncConfig | null>("sync_config_get"),
  /** An empty secret_key keeps the saved one. Rejects with a French message if R2 refuses the keys. */
  syncConfigSave: (config: SyncConfig) => invoke<void>("sync_config_save", { config }),
  syncDisable: () => invoke<void>("sync_disable"),
  syncNow: () => invoke<void>("sync_now"),
  exportDb: (path: string) => invoke<void>("export_db", { path }),
  importDb: (path: string) => invoke<void>("import_db", { path }),
  exportCsv: (path: string) => invoke<void>("export_csv", { path }),
  dashboard: (member: number | null, months: number | null, real = false) =>
    invoke<Dashboard>("dashboard", { member, months, real }),
  cpiLastMonth: () => invoke<string | null>("cpi_last_month"),
  updateCpi: () => invoke<string | null>("update_cpi"),
};
