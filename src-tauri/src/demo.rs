//! Demo family ("Famille Martin"): 3 members, 8 accounts, 1 flat + its loan, 18 months of balances.
//! Flagged `family.is_demo` so Paramètres can remove it; refused on a DB that already has a family.

use crate::calc::{mi, ms};
use crate::db::{R, check_month, clear_all, err, get_family};
use crate::presets::AccountKind;
use rusqlite::{Connection, params};

const MONTHS: i32 = 18;

/// (kind, label, institution, owner indexes, supports: (label, asset class, start €, monthly €, wobble €))
type Seed = (
    &'static str,
    &'static str,
    &'static str,
    &'static [usize],
    &'static [(&'static str, &'static str, i64, i64, i64)],
);

const ACCOUNTS: [Seed; 8] = [
    (
        "compte_courant",
        "Compte joint",
        "BoursoBank",
        &[0, 1],
        &[("Compte joint", "liquidites", 3_200, 15, 900)],
    ),
    (
        "livret_a",
        "Livret A Claire",
        "La Banque Postale",
        &[0],
        &[("Livret A Claire", "epargne_reglementee", 14_500, 250, 0)],
    ),
    (
        "livret_a",
        "Livret A Thomas",
        "Crédit Agricole",
        &[1],
        &[("Livret A Thomas", "epargne_reglementee", 18_900, 150, 0)],
    ),
    (
        "ldds",
        "LDDS Thomas",
        "Crédit Agricole",
        &[1],
        &[("LDDS Thomas", "epargne_reglementee", 6_000, 100, 0)],
    ),
    (
        "livret_a",
        "Livret A Léa",
        "La Banque Postale",
        &[2],
        &[("Livret A Léa", "epargne_reglementee", 1_850, 30, 0)],
    ),
    (
        "pea",
        "PEA Claire",
        "Fortuneo",
        &[0],
        &[("ETF MSCI World", "actions", 21_000, 300, 1_400)],
    ),
    (
        "assurance_vie",
        "Assurance-vie Thomas",
        "Linxea",
        &[1],
        &[
            ("Fonds euros", "fonds_euros", 32_000, 120, 0),
            ("UC Monde", "actions", 11_500, 80, 900),
        ],
    ),
    (
        "pee",
        "PEE Claire",
        "Amundi",
        &[0],
        &[("Fonds actions", "actions", 7_800, 110, 500)],
    ),
];

/// Deterministic pseudo-noise in [-4, 4], so the demo history is the same on every machine.
fn wobble(i: i32, salt: usize) -> i64 {
    ((i * 37 + salt as i32 * 11) % 9 - 4) as i64
}

/// Seeds the demo family with history ending at `end_month` ('YYYY-MM').
pub fn load(c: &mut Connection, end_month: &str) -> R<()> {
    check_month(end_month)?;
    if get_family(c)?.is_some() {
        return Err(
            "Une famille existe déjà : les données d'exemple ne peuvent pas la remplacer".into(),
        );
    }
    let end = mi(end_month);
    let first = end - MONTHS + 1;
    let tx = c.transaction().map_err(err)?;
    tx.execute(
        "INSERT INTO family (id, name, is_demo) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM family)), 'Famille Martin (exemple)', 1)",
        [],
    )
    .map_err(err)?;
    let mut members = vec![];
    for (name, year, color) in [
        ("Claire", 1986, "#0571b0"),
        ("Thomas", 1984, "#e09c08"),
        ("Léa", 2015, "#009e73"),
    ] {
        tx.execute(
            "INSERT INTO member (id, name, birth_year, color) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM member)), ?1, ?2, ?3)",
            params![name, year, color],
        )
        .map_err(err)?;
        members.push(tx.last_insert_rowid());
    }
    let opened = format!("{}-01", ms(first - 24));
    let mut salt = 0;
    for (kind, label, institution, owners, supports) in ACCOUNTS {
        debug_assert!(AccountKind::parse(kind).is_some());
        tx.execute(
            "INSERT INTO account (id, kind, label, institution, opened_on, position)
             VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM account)), ?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(position), 0) + 1 FROM account))",
            params![kind, label, institution, opened],
        )
        .map_err(err)?;
        let account = tx.last_insert_rowid();
        for &o in owners {
            tx.execute(
                "INSERT INTO account_owner (account_id, member_id) VALUES (?1, ?2)",
                [account, members[o]],
            )
            .map_err(err)?;
        }
        for &(hl, class, start, monthly, swing) in supports {
            salt += 1;
            tx.execute(
                "INSERT INTO holding (id, account_id, label, asset_class) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM holding)), ?1, ?2, ?3)",
                params![account, hl, class],
            )
            .map_err(err)?;
            let holding = tx.last_insert_rowid();
            for i in 0..MONTHS {
                let eur = start + monthly * i as i64 + swing * wobble(i, salt) / 4;
                let cents = eur * 100 + (wobble(i + 3, salt) + 4) * 7;
                tx.execute(
                    "INSERT INTO snapshot (holding_id, month, balance_cents) VALUES (?1, ?2, ?3)",
                    params![holding, ms(first + i), cents],
                )
                .map_err(err)?;
            }
        }
    }
    let bought = ms(first - 30);
    tx.execute(
        "INSERT INTO property (id, label, purchase_price_cents, purchase_date, share_pct, annual_growth_bp)
         VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM property)), 'Appartement à Lyon', 31500000, ?1, 100, 150)",
        [format!("{bought}-15")],
    )
    .map_err(err)?;
    let property = tx.last_insert_rowid();
    // One estimate per quarter, gently rising.
    for (k, i) in (0..MONTHS).step_by(3).enumerate() {
        tx.execute(
            "INSERT INTO property_valuation (property_id, month, value_cents) VALUES (?1, ?2, ?3)",
            params![property, ms(first + i), 33_000_000 + k as i64 * 150_000],
        )
        .map_err(err)?;
    }
    tx.execute(
        "INSERT INTO loan (id, property_id, label, principal_cents, annual_rate_bp, months, start_month,
           insurance_cents_per_month) VALUES (MAX(CAST(unixepoch('subsec') * 1e6 AS INTEGER) + abs(random()) % 1000, (SELECT COALESCE(MAX(id), 0) + 1 FROM loan)), ?1, 'Prêt immobilier', 25200000, 145, 300, ?2, 3200)",
        params![property, bought],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

/// Deletes everything, but only when the data is the demo family.
pub fn remove(c: &mut Connection) -> R<()> {
    match get_family(c)? {
        Some(f) if f.is_demo => clear_all(c),
        _ => Err("Ces données ne sont pas des données d'exemple".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{calc, db};

    #[test]
    fn demo_loads_is_dashboard_ready_and_removes() {
        let mut c = db::open_in_memory().unwrap();
        load(&mut c, "2026-09").unwrap();
        let d = db::load_data(&c).unwrap();
        assert!(db::get_family(&c).unwrap().unwrap().is_demo);
        assert_eq!(d.members.len(), 3);
        assert_eq!(d.accounts.len(), 8);
        assert_eq!((d.properties.len(), d.loans.len()), (1, 1));
        assert_eq!(calc::net_worth_by_month(&d).len(), 18);
        let s = calc::dashboard_summary(&d, calc::resolve_month(&d, None));
        assert_eq!(s.month.as_deref(), Some("2026-09"));
        let nw = s.net_worth.unwrap();
        assert!(nw.debt_cents > 0 && nw.property_cents > nw.debt_cents && nw.net_cents > 0);
        assert!(d.snapshots.iter().all(|s| s.balance_cents > 0));

        assert!(
            load(&mut c, "2026-09").is_err(),
            "never over an existing family"
        );
        remove(&mut c).unwrap();
        let d = db::load_data(&c).unwrap();
        assert!(db::get_family(&c).unwrap().is_none());
        assert!(d.members.is_empty() && d.accounts.is_empty() && d.snapshots.is_empty());
        assert!(d.properties.is_empty() && d.valuations.is_empty() && d.loans.is_empty());

        db::save_family(
            &c,
            &db::Family {
                id: None,
                name: "Vraie".into(),
                created_at: None,
                is_demo: false,
            },
        )
        .unwrap();
        assert!(remove(&mut c).is_err(), "real data is never wiped");
    }
}
