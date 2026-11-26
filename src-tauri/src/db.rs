//! SQLite storage: schema migrations, thin CRUD, backup and CSV export.
//! Money is always INTEGER cents; months are TEXT 'YYYY-MM'; dates are TEXT 'YYYY-MM-DD'.

use crate::presets::{ASSET_CLASSES, AccountKind};
use chrono::NaiveDate;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub type R<T> = Result<T, String>;

pub fn err(e: impl ToString) -> String {
    e.to_string()
}

/// 'RFN2', written in the SQLite header so import can recognise a RustFin DB.
pub const APP_ID: i32 = 0x5246_4E32;

const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE family (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
) STRICT;
CREATE TABLE member (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  birth_year INTEGER,
  color TEXT NOT NULL
) STRICT;
CREATE TABLE account (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL,
  label TEXT NOT NULL,
  institution TEXT NOT NULL DEFAULT '',
  opened_on TEXT NOT NULL,
  closed_on TEXT
) STRICT;
CREATE TABLE account_owner (
  account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
  member_id INTEGER NOT NULL REFERENCES member(id) ON DELETE CASCADE,
  PRIMARY KEY (account_id, member_id)
) STRICT;
CREATE TABLE holding (
  id INTEGER PRIMARY KEY,
  account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  asset_class TEXT NOT NULL
) STRICT;
CREATE TABLE snapshot (
  holding_id INTEGER NOT NULL REFERENCES holding(id) ON DELETE CASCADE,
  month TEXT NOT NULL,
  balance_cents INTEGER NOT NULL,
  units_milli INTEGER,
  PRIMARY KEY (holding_id, month)
) STRICT;
CREATE TABLE property (
  id INTEGER PRIMARY KEY,
  label TEXT NOT NULL,
  purchase_price_cents INTEGER NOT NULL,
  purchase_date TEXT NOT NULL,
  share_pct INTEGER NOT NULL DEFAULT 100 CHECK (share_pct BETWEEN 0 AND 100)
) STRICT;
CREATE TABLE property_valuation (
  property_id INTEGER NOT NULL REFERENCES property(id) ON DELETE CASCADE,
  month TEXT NOT NULL,
  value_cents INTEGER NOT NULL,
  PRIMARY KEY (property_id, month)
) STRICT;
CREATE TABLE loan (
  id INTEGER PRIMARY KEY,
  property_id INTEGER REFERENCES property(id) ON DELETE SET NULL,
  label TEXT NOT NULL,
  principal_cents INTEGER NOT NULL CHECK (principal_cents >= 0),
  annual_rate_bp INTEGER NOT NULL CHECK (annual_rate_bp >= 0),
  months INTEGER NOT NULL CHECK (months > 0),
  start_month TEXT NOT NULL,
  insurance_cents_per_month INTEGER NOT NULL DEFAULT 0
) STRICT;
"#,
    r#"
ALTER TABLE family ADD COLUMN is_demo INTEGER NOT NULL DEFAULT 0;
"#,
    // 0 = copied from the previous month by « Reprendre le mois précédent », not yet checked by the user.
    r#"
ALTER TABLE snapshot ADD COLUMN confirmed INTEGER NOT NULL DEFAULT 1;
"#,
    // Yearly appreciation applied after the last valuation, in basis points (150 = 1,5 %/an).
    r#"
ALTER TABLE property ADD COLUMN annual_growth_bp INTEGER NOT NULL DEFAULT 0
  CHECK (annual_growth_bp BETWEEN -2000 AND 2000);
"#,
    // INSEE consumer price index pulled from Paramètres; overrides the table built into `cpi.rs`.
    r#"
CREATE TABLE cpi (month TEXT PRIMARY KEY, value REAL NOT NULL) STRICT;
"#,
    // Cumulative net amount paid into an investment account (« total versé »), carried forward when empty.
    r#"
CREATE TABLE deposit (
  account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
  month TEXT NOT NULL,
  total_cents INTEGER NOT NULL,
  PRIMARY KEY (account_id, month)
) STRICT;
"#,
    // Free-text note for a month (« Corona Virus bourse »), shown in Saisie and the dashboard.
    r#"
CREATE TABLE note (month TEXT PRIMARY KEY, text TEXT NOT NULL) STRICT;
"#,
    // Display order chosen in Comptes (lower first), followed by every screen; ties fall back to id.
    r#"
ALTER TABLE account ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
UPDATE account SET position = id;
"#,
];

pub fn open(path: &Path) -> R<Connection> {
    init(Connection::open(path).map_err(err)?)
}

#[cfg(test)]
pub fn open_in_memory() -> R<Connection> {
    init(Connection::open_in_memory().map_err(err)?)
}

fn init(c: Connection) -> R<Connection> {
    c.pragma_update(None, "foreign_keys", true).map_err(err)?;
    migrate(&c)?;
    Ok(c)
}

fn migrate(c: &Connection) -> R<()> {
    let v: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(err)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(v as usize) {
        c.execute_batch(&format!(
            "BEGIN; {sql}; PRAGMA application_id = {APP_ID}; PRAGMA user_version = {}; COMMIT;",
            i + 1
        ))
        .map_err(|e| {
            let _ = c.execute_batch("ROLLBACK"); // leave the file as it was before this migration
            err(e)
        })?;
    }
    Ok(())
}

// ---------- validation (trust boundary: everything coming from the webview) ----------

pub fn check_month(m: &str) -> R<()> {
    match m.len() == 7 && NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").is_ok() {
        true => Ok(()),
        false => Err(format!("Mois invalide : {m} (attendu AAAA-MM)")),
    }
}

fn check_date(d: &str) -> R<()> {
    NaiveDate::parse_from_str(d, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| format!("Date invalide : {d} (attendu AAAA-MM-JJ)"))
}

/// Names typed by the user: required where the app shows nothing else, never longer than a screen line can hold.
fn check_name(what: &str, s: &str, required: bool) -> R<()> {
    if required && s.trim().is_empty() {
        return Err(format!("{what} : le nom est obligatoire"));
    }
    if s.chars().count() > 200 {
        return Err(format!("{what} : 200 caractères au plus"));
    }
    Ok(())
}

/// 100 milliards d'euros: far above any family, and every sum stays exact in the webview (2^53).
pub const MAX_CENTS: i64 = 10_000_000_000_000;

fn check_cents(c: i64) -> R<()> {
    match c.abs() <= MAX_CENTS {
        true => Ok(()),
        false => Err("Montant trop grand : 100 milliards d'euros au plus".into()),
    }
}

// ---------- models ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Family {
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub created_at: Option<String>,
    /// Set only by `demo::load`; never written by `save_family`.
    #[serde(default)]
    pub is_demo: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Member {
    pub id: Option<i64>,
    pub name: String,
    pub birth_year: Option<i64>,
    pub color: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Account {
    pub id: Option<i64>,
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub institution: String,
    pub opened_on: String,
    pub closed_on: Option<String>,
    /// Member ids (account_owner rows). Several owners = joint account.
    #[serde(default)]
    pub owners: Vec<i64>,
}

impl Account {
    pub fn kind(&self) -> AccountKind {
        AccountKind::parse(&self.kind).unwrap_or(AccountKind::Autre)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Holding {
    pub id: Option<i64>,
    pub account_id: i64,
    pub label: String,
    pub asset_class: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub holding_id: i64,
    pub month: String,
    pub balance_cents: i64,
    pub units_milli: Option<i64>,
    /// false = copied from the previous month, still to be checked.
    #[serde(default = "yes")]
    pub confirmed: bool,
}

/// Total paid into the account up to the end of `month` (deposits minus withdrawals), as on the statement.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Deposit {
    pub account_id: i64,
    pub month: String,
    pub total_cents: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    pub month: String,
    pub text: String,
}

pub const MAX_NOTE_CHARS: usize = 500;

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Property {
    pub id: Option<i64>,
    pub label: String,
    pub purchase_price_cents: i64,
    pub purchase_date: String,
    pub share_pct: i64,
    /// Yearly appreciation after the last valuation, basis points (-2000..=2000).
    #[serde(default)]
    pub annual_growth_bp: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PropertyValuation {
    pub property_id: i64,
    pub month: String,
    pub value_cents: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Loan {
    pub id: Option<i64>,
    pub property_id: Option<i64>,
    pub label: String,
    pub principal_cents: i64,
    pub annual_rate_bp: i64,
    pub months: i64,
    /// Month the loan is disbursed; the first instalment is due the month after.
    pub start_month: String,
    pub insurance_cents_per_month: i64,
}

/// Whole DB in memory: input of every calculation in `calc`.
#[derive(Default, Clone, Debug)]
pub struct Data {
    pub members: Vec<Member>,
    pub accounts: Vec<Account>,
    pub holdings: Vec<Holding>,
    pub snapshots: Vec<Snapshot>,
    pub deposits: Vec<Deposit>,
    pub properties: Vec<Property>,
    pub valuations: Vec<PropertyValuation>,
    pub loans: Vec<Loan>,
}

// ---------- reads ----------

fn list<T>(c: &Connection, sql: &str, f: impl FnMut(&Row) -> rusqlite::Result<T>) -> R<Vec<T>> {
    let mut st = c.prepare(sql).map_err(err)?;
    let rows = st.query_map([], f).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn get_family(c: &Connection) -> R<Option<Family>> {
    c.query_row(
        "SELECT id, name, created_at, is_demo FROM family ORDER BY id LIMIT 1",
        [],
        |r| {
            Ok(Family {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                is_demo: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(err)
}

pub fn list_members(c: &Connection) -> R<Vec<Member>> {
    list(
        c,
        "SELECT id, name, birth_year, color FROM member ORDER BY id",
        |r| {
            Ok(Member {
                id: r.get(0)?,
                name: r.get(1)?,
                birth_year: r.get(2)?,
                color: r.get(3)?,
            })
        },
    )
}

pub fn list_accounts(c: &Connection) -> R<Vec<Account>> {
    let mut accounts = list(
        c,
        "SELECT id, kind, label, institution, opened_on, closed_on FROM account ORDER BY position, id",
        |r| {
            Ok(Account {
                id: r.get(0)?,
                kind: r.get(1)?,
                label: r.get(2)?,
                institution: r.get(3)?,
                opened_on: r.get(4)?,
                closed_on: r.get(5)?,
                owners: vec![],
            })
        },
    )?;
    let owners: Vec<(i64, i64)> = list(
        c,
        "SELECT account_id, member_id FROM account_owner ORDER BY member_id",
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    for a in &mut accounts {
        a.owners = owners
            .iter()
            .filter(|o| Some(o.0) == a.id)
            .map(|o| o.1)
            .collect();
    }
    Ok(accounts)
}

pub fn list_holdings(c: &Connection) -> R<Vec<Holding>> {
    list(
        c,
        "SELECT id, account_id, label, asset_class FROM holding ORDER BY account_id, id",
        |r| {
            Ok(Holding {
                id: r.get(0)?,
                account_id: r.get(1)?,
                label: r.get(2)?,
                asset_class: r.get(3)?,
            })
        },
    )
}

pub fn list_snapshots(c: &Connection) -> R<Vec<Snapshot>> {
    list(
        c,
        "SELECT holding_id, month, balance_cents, units_milli, confirmed FROM snapshot ORDER BY month, holding_id",
        |r| {
            Ok(Snapshot {
                holding_id: r.get(0)?,
                month: r.get(1)?,
                balance_cents: r.get(2)?,
                units_milli: r.get(3)?,
                confirmed: r.get(4)?,
            })
        },
    )
}

pub fn list_deposits(c: &Connection) -> R<Vec<Deposit>> {
    list(
        c,
        "SELECT account_id, month, total_cents FROM deposit ORDER BY month, account_id",
        |r| {
            Ok(Deposit {
                account_id: r.get(0)?,
                month: r.get(1)?,
                total_cents: r.get(2)?,
            })
        },
    )
}

pub fn list_notes(c: &Connection) -> R<Vec<Note>> {
    list(c, "SELECT month, text FROM note ORDER BY month", |r| {
        Ok(Note {
            month: r.get(0)?,
            text: r.get(1)?,
        })
    })
}

pub fn list_properties(c: &Connection) -> R<Vec<Property>> {
    list(
        c,
        "SELECT id, label, purchase_price_cents, purchase_date, share_pct, annual_growth_bp FROM property ORDER BY id",
        |r| {
            Ok(Property {
                id: r.get(0)?,
                label: r.get(1)?,
                purchase_price_cents: r.get(2)?,
                purchase_date: r.get(3)?,
                share_pct: r.get(4)?,
                annual_growth_bp: r.get(5)?,
            })
        },
    )
}

pub fn list_valuations(c: &Connection) -> R<Vec<PropertyValuation>> {
    list(
        c,
        "SELECT property_id, month, value_cents FROM property_valuation ORDER BY month, property_id",
        |r| {
            Ok(PropertyValuation {
                property_id: r.get(0)?,
                month: r.get(1)?,
                value_cents: r.get(2)?,
            })
        },
    )
}

pub fn list_loans(c: &Connection) -> R<Vec<Loan>> {
    list(
        c,
        "SELECT id, property_id, label, principal_cents, annual_rate_bp, months, start_month,
                insurance_cents_per_month FROM loan ORDER BY id",
        |r| {
            Ok(Loan {
                id: r.get(0)?,
                property_id: r.get(1)?,
                label: r.get(2)?,
                principal_cents: r.get(3)?,
                annual_rate_bp: r.get(4)?,
                months: r.get(5)?,
                start_month: r.get(6)?,
                insurance_cents_per_month: r.get(7)?,
            })
        },
    )
}

pub fn load_data(c: &Connection) -> R<Data> {
    Ok(Data {
        members: list_members(c)?,
        accounts: list_accounts(c)?,
        holdings: list_holdings(c)?,
        snapshots: list_snapshots(c)?,
        deposits: list_deposits(c)?,
        properties: list_properties(c)?,
        valuations: list_valuations(c)?,
        loans: list_loans(c)?,
    })
}

// ---------- writes: `save_*` inserts when id is None, updates otherwise; returns the id ----------
// New ids are `ms timestamp × 1000 + random(0..999)` (never below MAX(id)+1): two synced devices
// inserting at once don't collide, creation order is kept, and they stay below JS MAX_SAFE_INTEGER.

fn upsert(
    c: &Connection,
    id: Option<i64>,
    insert: &str,
    update: &str,
    p: &[&dyn rusqlite::ToSql],
) -> R<i64> {
    match id {
        None => {
            c.execute(insert, p).map_err(err)?;
            Ok(c.last_insert_rowid())
        }
        Some(id) => {
            let mut all = p.to_vec();
            all.push(&id);
            match c.execute(update, all.as_slice()).map_err(err)? {
                0 => Err(format!("Élément {id} introuvable")),
                _ => Ok(id),
            }
        }
    }
}

pub fn save_family(c: &Connection, f: &Family) -> R<i64> {
    check_name("Famille", &f.name, true)?;
    upsert(
        c,
        f.id,
        "INSERT INTO family (id, name) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM family)), ?1)",
        "UPDATE family SET name=?1 WHERE id=?2",
        &[&f.name],
    )
}

pub fn save_member(c: &Connection, m: &Member) -> R<i64> {
    check_name("Membre", &m.name, true)?;
    upsert(
        c,
        m.id,
        "INSERT INTO member (id, name, birth_year, color) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM member)), ?1, ?2, ?3)",
        "UPDATE member SET name=?1, birth_year=?2, color=?3 WHERE id=?4",
        &[&m.name, &m.birth_year, &m.color],
    )
}

/// Saves the account and its owners; a new account gets its default holding.
pub fn save_account(c: &mut Connection, a: &Account) -> R<i64> {
    let kind = AccountKind::parse(&a.kind).ok_or(format!("Type de compte inconnu : {}", a.kind))?;
    check_date(&a.opened_on)?;
    check_name("Compte", &a.label, false)?;
    check_name("Établissement", &a.institution, false)?;
    if let Some(d) = &a.closed_on {
        check_date(d)?;
    }
    let tx = c.transaction().map_err(err)?;
    let id = upsert(
        &tx,
        a.id,
        "INSERT INTO account (id, kind, label, institution, opened_on, closed_on, position)
         VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM account)), ?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(position), 0) + 1 FROM account))",
        "UPDATE account SET kind=?1, label=?2, institution=?3, opened_on=?4, closed_on=?5 WHERE id=?6",
        &[
            &a.kind,
            &a.label,
            &a.institution,
            &a.opened_on,
            &a.closed_on,
        ],
    )?;
    tx.execute("DELETE FROM account_owner WHERE account_id=?1", [id])
        .map_err(err)?;
    for m in &a.owners {
        tx.execute(
            "INSERT OR IGNORE INTO account_owner (account_id, member_id) VALUES (?1, ?2)",
            [id, *m],
        )
        .map_err(err)?;
    }
    if a.id.is_none() {
        tx.execute(
            "INSERT INTO holding (id, account_id, label, asset_class) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM holding)), ?1, ?2, ?3)",
            params![id, a.label, kind.preset().default_asset_class],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Stores the display order: `ids` from first to last.
pub fn reorder_accounts(c: &mut Connection, ids: &[i64]) -> R<()> {
    let tx = c.transaction().map_err(err)?;
    for (i, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE account SET position=?1 WHERE id=?2",
            [i as i64 + 1, *id],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

pub fn save_holding(c: &Connection, h: &Holding) -> R<i64> {
    check_name("Support", &h.label, false)?;
    if !ASSET_CLASSES.contains(&h.asset_class.as_str()) {
        return Err(format!("Classe d'actifs inconnue : {}", h.asset_class));
    }
    if h.id.is_none() {
        let (kind, n): (String, i64) = c
            .query_row(
                "SELECT kind, (SELECT count(*) FROM holding WHERE account_id=a.id) FROM account a WHERE id=?1",
                [h.account_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| format!("Compte {} introuvable", h.account_id))?;
        let multi = AccountKind::parse(&kind).is_some_and(|k| k.preset().multi_holding);
        if n > 0 && !multi {
            return Err("Ce type de compte n'accepte qu'un seul support".into());
        }
    }
    upsert(
        c,
        h.id,
        "INSERT INTO holding (id, account_id, label, asset_class) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM holding)), ?1, ?2, ?3)",
        "UPDATE holding SET account_id=?1, label=?2, asset_class=?3 WHERE id=?4",
        &[&h.account_id, &h.label, &h.asset_class],
    )
}

pub fn save_snapshot(c: &Connection, s: &Snapshot) -> R<()> {
    check_month(&s.month)?;
    check_cents(s.balance_cents)?;
    c.execute(
        "INSERT INTO snapshot (holding_id, month, balance_cents, units_milli, confirmed) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (holding_id, month) DO UPDATE SET balance_cents=excluded.balance_cents,
         units_milli=excluded.units_milli, confirmed=excluded.confirmed",
        params![s.holding_id, s.month, s.balance_cents, s.units_milli, s.confirmed],
    )
    .map(|_| ())
    .map_err(err)
}

pub fn save_deposit(c: &Connection, d: &Deposit) -> R<()> {
    check_month(&d.month)?;
    check_cents(d.total_cents)?;
    c.execute(
        "INSERT INTO deposit (account_id, month, total_cents) VALUES (?1, ?2, ?3)
         ON CONFLICT (account_id, month) DO UPDATE SET total_cents=excluded.total_cents",
        params![d.account_id, d.month, d.total_cents],
    )
    .map(|_| ())
    .map_err(err)
}

/// An empty note deletes the month's note.
pub fn save_note(c: &Connection, month: &str, text: &str) -> R<()> {
    check_month(month)?;
    let text = text.trim();
    if text.chars().count() > MAX_NOTE_CHARS {
        return Err(format!(
            "Note trop longue : {MAX_NOTE_CHARS} caractères au plus"
        ));
    }
    match text.is_empty() {
        true => c.execute("DELETE FROM note WHERE month=?1", [month]),
        false => c.execute(
            "INSERT INTO note (month, text) VALUES (?1, ?2) ON CONFLICT (month) DO UPDATE SET text=excluded.text",
            [month, text],
        ),
    }
    .map(|_| ())
    .map_err(err)
}

/// « Reprendre le mois précédent »: every visible holding with no balance for `month` gets its last known
/// balance, flagged unconfirmed. Values already typed are never overwritten. Returns how many were copied.
pub fn copy_previous_month(c: &mut Connection, month: &str) -> R<usize> {
    check_month(month)?;
    let rows = crate::calc::entry_grid(&load_data(c)?, crate::calc::mi(month));
    let tx = c.transaction().map_err(err)?;
    let mut n = 0;
    for r in rows.iter().filter(|r| r.cents.is_none()) {
        if let Some(prev) = r.prev_cents {
            n += tx
                .execute(
                    "INSERT OR IGNORE INTO snapshot (holding_id, month, balance_cents, confirmed) VALUES (?1, ?2, ?3, 0)",
                    params![r.holding_id, month, prev],
                )
                .map_err(err)?;
        }
    }
    tx.commit().map_err(err)?;
    Ok(n)
}

pub fn save_property(c: &Connection, p: &Property) -> R<i64> {
    check_date(&p.purchase_date)?;
    check_name("Bien", &p.label, false)?;
    check_cents(p.purchase_price_cents)?;
    if !(-2000..=2000).contains(&p.annual_growth_bp) {
        return Err("Valorisation annuelle : entre -20 % et 20 %".into());
    }
    upsert(
        c,
        p.id,
        "INSERT INTO property (id, label, purchase_price_cents, purchase_date, share_pct, annual_growth_bp) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM property)), ?1, ?2, ?3, ?4, ?5)",
        "UPDATE property SET label=?1, purchase_price_cents=?2, purchase_date=?3, share_pct=?4, annual_growth_bp=?5 WHERE id=?6",
        &[
            &p.label,
            &p.purchase_price_cents,
            &p.purchase_date,
            &p.share_pct,
            &p.annual_growth_bp,
        ],
    )
}

pub fn save_valuation(c: &Connection, v: &PropertyValuation) -> R<()> {
    check_month(&v.month)?;
    check_cents(v.value_cents)?;
    c.execute(
        "INSERT INTO property_valuation (property_id, month, value_cents) VALUES (?1, ?2, ?3)
         ON CONFLICT (property_id, month) DO UPDATE SET value_cents=excluded.value_cents",
        params![v.property_id, v.month, v.value_cents],
    )
    .map(|_| ())
    .map_err(err)
}

/// Same limits as the loan table's CHECKs, in French, plus a 50-year cap on the duration.
pub fn check_loan(l: &Loan) -> R<()> {
    check_month(&l.start_month)?;
    check_name("Prêt", &l.label, false)?;
    check_cents(l.principal_cents)?;
    if l.principal_cents < 0 || l.annual_rate_bp < 0 || l.insurance_cents_per_month < 0 {
        return Err("Montant, taux et assurance doivent être positifs".into());
    }
    if !(1..=600).contains(&l.months) {
        return Err("Durée invalide : entre 1 mois et 50 ans".into());
    }
    Ok(())
}

pub fn save_loan(c: &Connection, l: &Loan) -> R<i64> {
    check_loan(l)?;
    upsert(
        c,
        l.id,
        "INSERT INTO loan (id, property_id, label, principal_cents, annual_rate_bp, months, start_month,
           insurance_cents_per_month) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM loan)), ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        "UPDATE loan SET property_id=?1, label=?2, principal_cents=?3, annual_rate_bp=?4, months=?5,
           start_month=?6, insurance_cents_per_month=?7 WHERE id=?8",
        &[
            &l.property_id,
            &l.label,
            &l.principal_cents,
            &l.annual_rate_bp,
            &l.months,
            &l.start_month,
            &l.insurance_cents_per_month,
        ],
    )
}

/// Tables deletable by id. Child rows go with ON DELETE CASCADE.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Table {
    Family,
    Member,
    Account,
    Holding,
    Property,
    Loan,
}

pub fn delete(c: &Connection, t: Table, id: i64) -> R<()> {
    let table = match t {
        Table::Family => "family",
        Table::Member => "member",
        Table::Account => "account",
        Table::Holding => "holding",
        Table::Property => "property",
        Table::Loan => "loan",
    };
    c.execute(&format!("DELETE FROM {table} WHERE id=?1"), [id])
        .map(|_| ())
        .map_err(err)
}

pub fn delete_snapshot(c: &Connection, holding_id: i64, month: &str) -> R<()> {
    c.execute(
        "DELETE FROM snapshot WHERE holding_id=?1 AND month=?2",
        params![holding_id, month],
    )
    .map(|_| ())
    .map_err(err)
}

pub fn delete_deposit(c: &Connection, account_id: i64, month: &str) -> R<()> {
    c.execute(
        "DELETE FROM deposit WHERE account_id=?1 AND month=?2",
        params![account_id, month],
    )
    .map(|_| ())
    .map_err(err)
}

pub fn delete_valuation(c: &Connection, property_id: i64, month: &str) -> R<()> {
    c.execute(
        "DELETE FROM property_valuation WHERE property_id=?1 AND month=?2",
        params![property_id, month],
    )
    .map(|_| ())
    .map_err(err)
}

/// Empties every table (children go with ON DELETE CASCADE), in one transaction.
pub fn clear_all(c: &mut Connection) -> R<()> {
    let tx = c.transaction().map_err(err)?;
    tx.execute_batch(
        "DELETE FROM note; DELETE FROM loan; DELETE FROM property; DELETE FROM account; DELETE FROM member; DELETE FROM family;",
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

// ---------- backup ----------

/// Consistent copy of the live DB to `dest` (overwritten: the user picked it in a save dialog).
pub fn export_db(c: &Connection, dest: &Path) -> R<()> {
    if dest.exists() {
        std::fs::remove_file(dest).map_err(err)?;
    }
    c.execute("VACUUM INTO ?1", [dest.to_string_lossy()])
        .map(|_| ())
        .map_err(err)
}

/// Refuses anything that is not a healthy RustFin DB this version can read.
pub fn validate_rustfin_db(path: &Path) -> R<()> {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let bad = || format!("« {name} » n'est pas une sauvegarde RustFin valide");
    let c =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| bad())?;
    let app: i32 = c
        .pragma_query_value(None, "application_id", |r| r.get(0))
        .map_err(|_| bad())?;
    let ver: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|_| bad())?;
    let ok: String = c
        .pragma_query_value(None, "quick_check", |r| r.get(0))
        .map_err(|_| bad())?;
    if app != APP_ID || ver == 0 || ok != "ok" {
        return Err(bad());
    }
    if ver as usize > MIGRATIONS.len() {
        return Err("Cette sauvegarde vient d'une version plus récente de RustFin".into());
    }
    Ok(())
}

/// Replaces the live DB at `db_path` with `src`, keeping `<db>.bak`. `conn` is reopened on the new file.
pub fn import_db(conn: &mut Connection, db_path: &Path, src: &Path) -> R<()> {
    validate_rustfin_db(src)?;
    let bak = db_path.with_extension("sqlite.bak");
    export_db(conn, &bak)?;
    *conn = Connection::open_in_memory().map_err(err)?; // release the file before overwriting it
    let copied = std::fs::copy(src, db_path);
    if copied.is_err() {
        std::fs::copy(&bak, db_path).map_err(err)?;
    }
    *conn = open(db_path)?; // also migrates an older backup
    copied.map(|_| ()).map_err(err)
}

/// Copies the DB file into `dir` before the app opens it, keeping the `keep` newest copies.
/// Runs before migrations, so a failed upgrade can always be undone by hand.
pub fn backup_on_start(db_path: &Path, dir: &Path, keep: usize) -> R<()> {
    if !db_path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(err)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S");
    std::fs::copy(db_path, dir.join(format!("rustfin-{stamp}.sqlite"))).map_err(err)?;
    let mut old: Vec<_> = std::fs::read_dir(dir)
        .map_err(err)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("rustfin-"))
        })
        .collect();
    old.sort(); // names sort by date
    for p in &old[..old.len().saturating_sub(keep)] {
        std::fs::remove_file(p).map_err(err)?;
    }
    Ok(())
}

// ---------- CSV ----------

fn csv_field(s: &str) -> String {
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// French decimal: 123456 → "1234,56".
pub fn cents_fr(c: i64) -> String {
    format!(
        "{}{},{:02}",
        if c < 0 { "-" } else { "" },
        (c / 100).abs(),
        (c % 100).abs()
    )
}

/// Every snapshot and property valuation as one `;`-separated CSV (French Excel friendly).
pub fn export_csv(c: &Connection, dest: &Path) -> R<()> {
    let d = load_data(c)?;
    let mut out = String::from(
        "type;mois;titulaires;type_compte;compte;etablissement;support;classe;montant_eur\n",
    );
    for s in &d.snapshots {
        let Some(h) = d.holdings.iter().find(|h| h.id == Some(s.holding_id)) else {
            continue;
        };
        let Some(a) = d.accounts.iter().find(|a| a.id == Some(h.account_id)) else {
            continue;
        };
        let owners: Vec<&str> = d
            .members
            .iter()
            .filter(|m| m.id.is_some_and(|id| a.owners.contains(&id)))
            .map(|m| m.name.as_str())
            .collect();
        let row = [
            "compte",
            &s.month,
            &owners.join(", "),
            a.kind().preset().label,
            &a.label,
            &a.institution,
            &h.label,
            &h.asset_class,
            &cents_fr(s.balance_cents),
        ];
        out += &row.map(csv_field).join(";");
        out.push('\n');
    }
    for v in &d.valuations {
        let Some(p) = d.properties.iter().find(|p| p.id == Some(v.property_id)) else {
            continue;
        };
        let row = [
            "bien",
            &v.month,
            "",
            "",
            &p.label,
            "",
            "",
            "immobilier",
            &cents_fr(v.value_cents),
        ];
        out += &row.map(csv_field).join(";");
        out.push('\n');
    }
    std::fs::write(dest, out).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_in_memory() {
        let mut c = open_in_memory().unwrap();
        save_family(
            &c,
            &Family {
                id: None,
                name: "Famille Test".into(),
                created_at: None,
                is_demo: false,
            },
        )
        .unwrap();
        let m1 = save_member(
            &c,
            &Member {
                id: None,
                name: "Alice".into(),
                birth_year: Some(1985),
                color: "#c33".into(),
            },
        )
        .unwrap();
        let m2 = save_member(
            &c,
            &Member {
                id: None,
                name: "Bob".into(),
                birth_year: None,
                color: "#33c".into(),
            },
        )
        .unwrap();
        let acc = Account {
            id: None,
            kind: "assurance_vie".into(),
            label: "AV Alice".into(),
            institution: "Banque".into(),
            opened_on: "2020-01-15".into(),
            closed_on: None,
            owners: vec![m1, m2],
        };
        let a = save_account(&mut c, &acc).unwrap();
        let b = save_account(
            &mut c,
            &Account {
                id: None,
                label: "AV Bob".into(),
                ..acc.clone()
            },
        )
        .unwrap();
        reorder_accounts(&mut c, &[b, a]).unwrap();
        let x = save_account(
            &mut c,
            &Account {
                id: None,
                label: "AV 3".into(),
                ..acc.clone()
            },
        )
        .unwrap();
        save_account(
            &mut c,
            &Account {
                id: Some(b),
                ..acc.clone()
            },
        )
        .unwrap();
        let order: Vec<_> = list_accounts(&c)
            .unwrap()
            .iter()
            .map(|a| a.id.unwrap())
            .collect();
        assert_eq!(
            order,
            [b, a, x],
            "chosen order kept on update, new account last"
        );
        for id in [b, x] {
            delete(&c, Table::Account, id).unwrap(); // keep the rest of the test on one account
        }
        let hs = list_holdings(&c).unwrap();
        assert_eq!(hs.len(), 1, "default holding created");
        assert_eq!(hs[0].asset_class, "fonds_euros");
        let h2 = save_holding(
            &c,
            &Holding {
                id: None,
                account_id: a,
                label: "UC Monde".into(),
                asset_class: "actions".into(),
            },
        )
        .unwrap();
        save_snapshot(
            &c,
            &Snapshot {
                holding_id: h2,
                month: "2026-01".into(),
                balance_cents: 123_456,
                units_milli: Some(10_500),
                confirmed: true,
            },
        )
        .unwrap();
        save_snapshot(
            &c,
            &Snapshot {
                holding_id: h2,
                month: "2026-01".into(),
                balance_cents: 200_000,
                units_milli: None,
                confirmed: true,
            },
        )
        .unwrap();
        let p = save_property(
            &c,
            &Property {
                id: None,
                label: "Maison".into(),
                purchase_price_cents: 30_000_000,
                purchase_date: "2019-06-01".into(),
                share_pct: 50,
                annual_growth_bp: 150,
            },
        )
        .unwrap();
        let too_fast = Property {
            id: Some(p),
            label: "Maison".into(),
            purchase_price_cents: 30_000_000,
            purchase_date: "2019-06-01".into(),
            share_pct: 50,
            annual_growth_bp: 2_001,
        };
        assert!(save_property(&c, &too_fast).is_err());
        assert_eq!(list_properties(&c).unwrap()[0].annual_growth_bp, 150);
        save_valuation(
            &c,
            &PropertyValuation {
                property_id: p,
                month: "2026-01".into(),
                value_cents: 32_000_000,
            },
        )
        .unwrap();
        save_loan(
            &c,
            &Loan {
                id: None,
                property_id: Some(p),
                label: "Prêt".into(),
                principal_cents: 20_000_000,
                annual_rate_bp: 350,
                months: 240,
                start_month: "2019-07".into(),
                insurance_cents_per_month: 3_000,
            },
        )
        .unwrap();

        let d = load_data(&c).unwrap();
        assert_eq!(get_family(&c).unwrap().unwrap().name, "Famille Test");
        assert_eq!(d.members.len(), 2);
        assert_eq!(
            d.accounts[0],
            Account {
                id: Some(a),
                ..acc.clone()
            }
        );
        assert_eq!(
            d.snapshots,
            vec![Snapshot {
                holding_id: h2,
                month: "2026-01".into(),
                balance_cents: 200_000,
                units_milli: None,
                confirmed: true,
            }]
        );
        assert_eq!(d.properties[0].share_pct, 50);
        assert_eq!(d.loans[0].property_id, Some(p));

        // validation at the boundary
        assert!(
            save_snapshot(
                &c,
                &Snapshot {
                    holding_id: h2,
                    month: "2026-13".into(),
                    balance_cents: 1,
                    units_milli: None,
                    confirmed: true,
                }
            )
            .is_err()
        );
        assert!(
            save_account(
                &mut c,
                &Account {
                    kind: "nope".into(),
                    ..acc.clone()
                }
            )
            .is_err()
        );
        let la = save_account(
            &mut c,
            &Account {
                kind: "livret_a".into(),
                ..acc.clone()
            },
        )
        .unwrap();
        assert!(
            save_holding(
                &c,
                &Holding {
                    id: None,
                    account_id: la,
                    label: "x".into(),
                    asset_class: "autre".into()
                }
            )
            .is_err()
        );

        let l = &list_loans(&c).unwrap()[0];
        for bad in [
            Loan {
                months: 0,
                ..l.clone()
            },
            Loan {
                months: 601,
                ..l.clone()
            },
            Loan {
                annual_rate_bp: -1,
                ..l.clone()
            },
        ] {
            assert!(check_loan(&bad).is_err());
        }

        // cascade
        delete(&c, Table::Account, a).unwrap();
        assert!(list_snapshots(&c).unwrap().is_empty());
        delete(&c, Table::Property, p).unwrap();
        assert_eq!(list_loans(&c).unwrap()[0].property_id, None);
    }

    #[test]
    fn export_validate_import() {
        let dir = std::env::temp_dir().join(format!("rustfin_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let live = dir.join("rustfin.sqlite");
        let _ = std::fs::remove_file(&live);
        let mut c = open(&live).unwrap();
        save_member(
            &c,
            &Member {
                id: None,
                name: "Alice".into(),
                birth_year: None,
                color: "#000".into(),
            },
        )
        .unwrap();
        let backup = dir.join("backup.sqlite");
        export_db(&c, &backup).unwrap();
        save_member(
            &c,
            &Member {
                id: None,
                name: "Bob".into(),
                birth_year: None,
                color: "#000".into(),
            },
        )
        .unwrap();

        let junk = dir.join("junk.sqlite");
        std::fs::write(&junk, b"not a db").unwrap();
        assert!(import_db(&mut c, &live, &junk).is_err());
        let other = dir.join("other.sqlite"); // a healthy SQLite file from another app
        Connection::open(&other)
            .unwrap()
            .execute_batch(
                "CREATE TABLE member (id INTEGER, name TEXT); INSERT INTO member VALUES (1, 'x');",
            )
            .unwrap();
        let e = import_db(&mut c, &live, &other).unwrap_err();
        assert!(e.contains("n'est pas une sauvegarde RustFin"), "{e}");
        assert_eq!(
            list_members(&c).unwrap().len(),
            2,
            "live DB untouched after a refused import"
        );

        import_db(&mut c, &live, &backup).unwrap();
        assert_eq!(list_members(&c).unwrap().len(), 1);
        assert!(live.with_extension("sqlite.bak").exists());
        assert_eq!(cents_fr(-5), "-0,05");
        export_csv(&c, &dir.join("out.csv")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_bad_names_and_huge_amounts() {
        let c = open_in_memory().unwrap();
        let fam = |name: &str| Family {
            id: None,
            name: name.into(),
            created_at: None,
            is_demo: false,
        };
        assert!(save_family(&c, &fam("  ")).is_err());
        assert!(save_family(&c, &fam(&"é".repeat(201))).is_err());
        assert!(
            save_family(&c, &fam(&"é".repeat(200))).is_ok(),
            "200 accented chars fit"
        );
        let snap = |cents| Snapshot {
            holding_id: 1,
            month: "2026-09".into(),
            balance_cents: cents,
            units_milli: None,
            confirmed: true,
        };
        let e = save_snapshot(&c, &snap(MAX_CENTS + 1)).unwrap_err();
        assert!(e.contains("trop grand"), "{e}");
        assert!(save_snapshot(&c, &snap(-MAX_CENTS - 1)).is_err());
    }

    #[test]
    fn backups_on_start_keep_the_newest() {
        let dir = std::env::temp_dir().join(format!("rustfin_bk_{}", std::process::id()));
        let bk = dir.join("backups");
        std::fs::create_dir_all(&bk).unwrap();
        let live = dir.join("rustfin.sqlite");
        backup_on_start(&live, &bk, 10).unwrap(); // first start: nothing to save
        assert_eq!(std::fs::read_dir(&bk).unwrap().count(), 0);
        drop(open(&live).unwrap());
        for i in 0..12 {
            std::fs::write(
                bk.join(format!("rustfin-2000-01-{:02}_000000.sqlite", i + 1)),
                b"old",
            )
            .unwrap();
        }
        std::fs::write(bk.join("notes.txt"), b"not ours").unwrap();
        backup_on_start(&live, &bk, 10).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&bk)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 11, "10 backups + the foreign file");
        assert_eq!(names[0], "notes.txt");
        assert_eq!(
            names[1], "rustfin-2000-01-04_000000.sqlite",
            "the 3 oldest are gone"
        );
        assert!(
            validate_rustfin_db(&bk.join(&names[10])).is_ok(),
            "the new copy is a real DB"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn notes_upsert_and_empty_deletes() {
        let c = open_in_memory().unwrap();
        save_note(&c, "2020-03", " Corona ").unwrap();
        save_note(&c, "2020-03", "Corona Virus bourse").unwrap();
        save_note(&c, "2020-04", "Rebond").unwrap();
        let n = list_notes(&c).unwrap();
        assert_eq!((n.len(), n[0].text.as_str()), (2, "Corona Virus bourse"));
        save_note(&c, "2020-04", "  ").unwrap();
        assert_eq!(list_notes(&c).unwrap().len(), 1, "empty text deletes");
        assert!(save_note(&c, "2020-13", "x").is_err());
        assert!(save_note(&c, "2020-05", &"x".repeat(MAX_NOTE_CHARS + 1)).is_err());
    }

    /// The monthly entry ritual against a real file: copy, confirm, edit, then reopen the file.
    #[test]
    fn monthly_entry_persists_across_reopen() {
        let dir = std::env::temp_dir().join(format!("rustfin_entry_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rustfin.sqlite");
        let _ = std::fs::remove_file(&path);
        let mut c = open(&path).unwrap();
        crate::demo::load(&mut c, "2026-08").unwrap();
        let rows = crate::calc::entry_grid(&load_data(&c).unwrap(), crate::calc::mi("2026-09"));
        assert_eq!(
            rows.len(),
            9,
            "8 accounts, the assurance-vie has 2 supports"
        );
        assert!(
            rows.iter()
                .all(|r| r.cents.is_none() && r.prev_cents.is_some())
        );

        // The user types one value first, then copies the rest.
        let (typed, other) = (rows[0].holding_id, rows[1].holding_id);
        let snap = |h, cents, confirmed| Snapshot {
            holding_id: h,
            month: "2026-09".into(),
            balance_cents: cents,
            units_milli: None,
            confirmed,
        };
        save_snapshot(&c, &snap(typed, 4_242, true)).unwrap();
        assert_eq!(copy_previous_month(&mut c, "2026-09").unwrap(), 8);
        assert_eq!(
            copy_previous_month(&mut c, "2026-09").unwrap(),
            0,
            "idempotent"
        );
        // Confirm a copied cell with a new value.
        save_snapshot(&c, &snap(other, 1_000_000, true)).unwrap();
        assert!(copy_previous_month(&mut c, "13-2026").is_err());
        drop(c);

        let c = open(&path).unwrap();
        let rows = crate::calc::entry_grid(&load_data(&c).unwrap(), crate::calc::mi("2026-09"));
        assert_eq!(
            (rows[0].cents, rows[0].confirmed),
            (Some(4_242), true),
            "typed value kept, not overwritten"
        );
        assert_eq!((rows[1].cents, rows[1].confirmed), (Some(1_000_000), true));
        for r in &rows[2..] {
            assert_eq!(
                (r.cents, r.confirmed),
                (r.prev_cents, false),
                "copied, still to confirm"
            );
        }
        drop(c);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
