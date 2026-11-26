//! INSEE consumer price index (base 2025, all households, France): built-in table, refreshed from INSEE on demand.

use crate::calc::{mi, ms};
use crate::db::{R, err};
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::time::Duration;

/// Monthly series 011814630, fetched from `URL` at build time (2000-01 to 2026-09).
const BUILT_IN: &str = include_str!("cpi.csv");
const URL: &str = "https://bdm.insee.fr/series/sdmx/data/SERIES_BDM/011814630?startPeriod=2000-01";

/// Month index → CPI.
pub type Cpi = BTreeMap<i32, f64>;

/// Built-in rows, overridden and extended by the rows pulled from INSEE.
pub fn table(c: &Connection) -> R<Cpi> {
    let mut t: Cpi = BUILT_IN
        .lines()
        .filter_map(|l| {
            let (m, v) = l.split_once(',')?;
            Some((mi(m), v.parse().ok()?))
        })
        .collect();
    let mut q = c.prepare("SELECT month, value FROM cpi").map_err(err)?;
    let rows = q
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))
        .map_err(err)?;
    for r in rows {
        let (m, v) = r.map_err(err)?;
        t.insert(mi(&m), v);
    }
    Ok(t)
}

/// Last month with a known index.
pub fn last(t: &Cpi) -> Option<String> {
    t.keys().next_back().map(|&m| ms(m))
}

/// Index at `m`: the last known one at or before `m` (INSEE lags a month or two), else the first one.
fn idx(t: &Cpi, m: i32) -> f64 {
    t.range(..=m)
        .next_back()
        .or_else(|| t.iter().next())
        .map_or(1.0, |(_, &v)| v)
}

/// Multiplier turning euros of month `m` into euros of month `reference`.
pub fn factor(t: &Cpi, m: i32, reference: i32) -> f64 {
    idx(t, reference) / idx(t, m)
}

/// `(month, value)` of every `<Obs>` of an INSEE SDMX answer.
// shortcut: plain string scan of the attributes, no XML parser; switch to one if INSEE changes the format.
fn parse(xml: &str) -> Vec<(String, f64)> {
    let attr = |obs: &str, name: &str| {
        let s = obs.find(&format!("{name}=\""))? + name.len() + 2;
        Some(obs[s..].split('"').next()?.to_string())
    };
    xml.split("<Obs ")
        .skip(1)
        .filter_map(|o| {
            let o = o.split('>').next()?;
            let m = attr(o, "TIME_PERIOD")?;
            let v = attr(o, "OBS_VALUE")?.parse().ok()?;
            (crate::db::check_month(&m).is_ok()).then_some((m, v))
        })
        .collect()
}

/// Pulls the series from INSEE (network, up to 20 s).
pub fn fetch() -> R<Vec<(String, f64)>> {
    let xml = ureq::get(URL)
        .config()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| format!("Impossible de joindre l'INSEE : {e}"))?;
    let rows = parse(&xml);
    if rows.is_empty() {
        return Err("Réponse de l'INSEE illisible : aucun indice trouvé".into());
    }
    Ok(rows)
}

pub fn store(c: &mut Connection, rows: &[(String, f64)]) -> R<()> {
    let tx = c.transaction().map_err(err)?;
    for (m, v) in rows {
        tx.execute(
            "INSERT INTO cpi (month, value) VALUES (?1, ?2) ON CONFLICT(month) DO UPDATE SET value=?2",
            rusqlite::params![m, v],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_insee_observations() {
        let xml = r#"<Series IDBANK="011814630"><Obs TIME_PERIOD="2026-09" OBS_VALUE="103.07" OBS_STATUS="A"/>
            <Obs TIME_PERIOD="2026-08" OBS_VALUE="103.35"/><Obs TIME_PERIOD="bad" OBS_VALUE="1"/></Series>"#;
        assert_eq!(
            parse(xml),
            vec![("2026-09".into(), 103.07), ("2026-08".into(), 103.35)]
        );
    }

    #[test]
    fn factor_carries_the_index_at_both_ends() {
        let t: Cpi = [(mi("2020-01"), 100.0), (mi("2021-01"), 110.0)].into();
        assert_eq!(factor(&t, mi("2020-01"), mi("2021-01")), 1.1);
        assert_eq!(factor(&t, mi("2019-06"), mi("2022-03")), 1.1); // before the start, after the end
        assert_eq!(factor(&t, mi("2020-07"), mi("2021-01")), 1.1); // carried forward from 2020-01
        assert_eq!(factor(&t, mi("2021-01"), mi("2021-01")), 1.0);
    }

    #[test]
    fn db_rows_override_the_built_in_table() {
        let c = crate::db::open_in_memory().unwrap();
        let before = table(&c).unwrap();
        assert_eq!(last(&before).as_deref(), Some("2026-09"));
        let mut c = c;
        store(&mut c, &[("2026-09".into(), 1.0), ("2026-10".into(), 2.0)]).unwrap();
        let t = table(&c).unwrap();
        assert_eq!(t[&mi("2026-09")], 1.0);
        assert_eq!(last(&t).as_deref(), Some("2026-10"));
    }

    #[test]
    #[ignore = "network"]
    fn fetches_insee() {
        let rows = fetch().unwrap();
        assert!(rows.iter().any(|(m, _)| m == "2026-09"));
    }
}
