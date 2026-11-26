//! « Tableau de bord » in one read: every chart's series, ready to draw, for the family or one member.

use crate::calc::{
    self, CeilingFill, Labelled, Matrix, NetWorthPoint, Node, PropertyEquity, closed_before,
    member_share, mi, ms, split, ytd_base,
};
use crate::cpi::{self, Cpi};
use crate::db::{Account, Data};
use crate::presets::ASSET_CLASSES;
use serde::Serialize;
use std::collections::HashMap;

/// French labels of `presets::ASSET_CLASSES`, same order (the order is the chart colour slot).
const CLASS_LABELS: [&str; 7] = [
    "Liquidités",
    "Épargne réglementée",
    "Actions",
    "Fonds euros",
    "Immobilier",
    "Crypto",
    "Autre",
];

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Point {
    pub month: String,
    pub financial_cents: i64,
    pub property_cents: i64,
    pub debt_cents: i64,
    pub net_cents: i64,
    /// Change of `net_cents` since the previous month; None on the first month with data.
    pub mom_cents: Option<i64>,
    /// Change since last December; None when that December precedes the data.
    pub ytd_cents: Option<i64>,
    /// Livrets, PEL, CEL: Σ min(balance, ceiling) / Σ ceiling; None without such an account.
    pub regulated_fill: Option<f64>,
    /// Cents per asset class, order of `Dashboard::classes`; "immobilier" includes the property share.
    pub classes: Vec<i64>,
    /// Value of the accounts whose « total versé » is known at this month, and that total.
    pub invested_value_cents: i64,
    pub invested_cents: i64,
}

/// Gain of one investment account with a « total versé », at the reference month.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Investment {
    pub account_id: i64,
    pub label: String,
    pub kind: String,
    pub value_cents: i64,
    pub deposits_cents: i64,
    pub gain_cents: i64,
    /// gain / deposits; None when nothing (or less than nothing) was paid in.
    pub gain_ratio: Option<f64>,
}

/// One account behind a cell of the members × kinds matrix, with the member's share.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CellAccount {
    pub member_id: i64,
    pub kind: String,
    pub account_id: i64,
    pub label: String,
    pub cents: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Dashboard {
    /// Latest month with data (the reference month of every snapshot chart); None when nothing is entered.
    pub month: Option<String>,
    pub member_id: Option<i64>,
    pub classes: Vec<Labelled>,
    /// The `months` last months (all when None), oldest first.
    pub series: Vec<Point>,
    pub matrix: Option<Matrix>,
    pub cell_accounts: Vec<CellAccount>,
    /// Accounts × the last min(months, 12) months, change in cents.
    pub deltas: Option<Matrix>,
    pub tree: Option<Node>,
    /// Points restricted to the same months as `series`.
    pub equity: Vec<PropertyEquity>,
    pub ceilings: Vec<CeilingFill>,
    pub investments: Vec<Investment>,
    /// The `FORECAST_MONTHS` months after `month`; empty with fewer than 3 months of data.
    pub forecast: Vec<NetWorthPoint>,
}

pub const FORECAST_MONTHS: i32 = 12;

/// The member's view of the data: their accounts only, each holding cut to their equal share (same split
/// as the allocation tree), no property or loan (the schema gives those to the family, not to a member).
pub fn for_member(d: &Data, member: i64) -> Data {
    let accounts: HashMap<i64, &Account> = d
        .accounts
        .iter()
        .filter(|a| a.owners.contains(&member))
        .filter_map(|a| Some((a.id?, a)))
        .collect();
    // holding id → (owner count, member's position among the owners)
    let shares: HashMap<i64, (usize, usize)> = d
        .holdings
        .iter()
        .filter_map(|h| {
            let a = accounts.get(&h.account_id)?;
            let k = a.owners.iter().position(|&o| o == member)?;
            Some((h.id?, (a.owners.len(), k)))
        })
        .collect();
    Data {
        members: d
            .members
            .iter()
            .filter(|p| p.id == Some(member))
            .cloned()
            .collect(),
        accounts: d
            .accounts
            .iter()
            .filter(|a| a.owners.contains(&member))
            .map(|a| Account {
                owners: vec![member],
                ..a.clone()
            })
            .collect(),
        holdings: d
            .holdings
            .iter()
            .filter(|h| h.id.is_some_and(|id| shares.contains_key(&id)))
            .cloned()
            .collect(),
        snapshots: d
            .snapshots
            .iter()
            .filter_map(|s| {
                let &(n, k) = shares.get(&s.holding_id)?;
                let mut s = s.clone();
                s.balance_cents = split(s.balance_cents, n, k);
                Some(s)
            })
            .collect(),
        deposits: d
            .deposits
            .iter()
            .filter_map(|x| {
                let a = accounts.get(&x.account_id)?;
                let k = a.owners.iter().position(|&o| o == member)?;
                let mut x = x.clone();
                x.total_cents = split(x.total_cents, a.owners.len(), k);
                Some(x)
            })
            .collect(),
        ..Data::default()
    }
}

fn regulated_fill(d: &Data, m: i32) -> Option<f64> {
    let (filled, ceiling) = d
        .accounts
        .iter()
        .filter(|a| !closed_before(a, m) && mi(&a.opened_on) <= m)
        .filter(|a| a.kind().preset().default_asset_class == "epargne_reglementee")
        .filter_map(|a| {
            let c = a.kind().preset().ceiling_cents?;
            Some((calc::account_balance(d, a.id?, m).clamp(0, c), c))
        })
        .fold((0, 0), |(f, c), (x, y)| (f + x, c + y));
    (ceiling > 0).then(|| filled as f64 / ceiling as f64)
}

fn point(d: &Data, m: i32) -> Point {
    let nw = calc::net_worth_at(d, m);
    let classes = ASSET_CLASSES
        .iter()
        .map(|&c| {
            let held: i64 = d
                .holdings
                .iter()
                .filter(|h| h.asset_class == c)
                .filter_map(|h| Some(calc::holding_balance(d, h.id?, m)))
                .sum();
            held + if c == "immobilier" {
                nw.property_cents
            } else {
                0
            }
        })
        .collect();
    let (invested_value_cents, invested_cents) =
        investments(d, m).iter().fold((0, 0), |(v, p), i| {
            (v + i.value_cents, p + i.deposits_cents)
        });
    Point {
        month: nw.month,
        financial_cents: nw.financial_cents,
        property_cents: nw.property_cents,
        debt_cents: nw.debt_cents,
        net_cents: nw.net_cents,
        mom_cents: None,
        ytd_cents: None,
        regulated_fill: regulated_fill(d, m),
        classes,
        invested_value_cents,
        invested_cents,
    }
}

fn investments(d: &Data, m: i32) -> Vec<Investment> {
    d.accounts
        .iter()
        .filter_map(|a| {
            let id = a.id?;
            let deposits_cents = calc::account_deposits(d, id, m)?;
            let value_cents = calc::account_balance(d, id, m);
            let gain_cents = value_cents - deposits_cents;
            Some(Investment {
                account_id: id,
                label: a.label.clone(),
                kind: a.kind.clone(),
                value_cents,
                deposits_cents,
                gain_cents,
                gain_ratio: (deposits_cents > 0).then(|| gain_cents as f64 / deposits_cents as f64),
            })
        })
        .collect()
}

/// Scales every amount of `p` by `f` (euros of one month into euros of another).
fn deflate(p: &mut Point, f: f64) {
    let r = |c: &mut i64| *c = (*c as f64 * f).round() as i64;
    r(&mut p.financial_cents);
    r(&mut p.property_cents);
    r(&mut p.debt_cents);
    r(&mut p.net_cents);
    r(&mut p.invested_value_cents);
    r(&mut p.invested_cents);
    p.classes.iter_mut().for_each(r);
}

/// Placements after the last month of `fin` (monthly values from month index `first`): each month adds
/// the mean change of the last 12 months, plus, with a year of changes or more, how much that calendar
/// month usually beats the average change (seasonality).
fn forecast_financial(fin: &[i64], first: i32, months: i32) -> Vec<i64> {
    if fin.len() < 3 {
        return vec![];
    }
    // deltas[i] is the change into month first + i + 1
    let deltas: Vec<f64> = fin.windows(2).map(|w| (w[1] - w[0]) as f64).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let trend = mean(&deltas[deltas.len().saturating_sub(12)..]);
    let overall = mean(&deltas);
    let offset = |k: i32| {
        if deltas.len() < 12 {
            return 0.0;
        }
        let same: Vec<f64> = (0..deltas.len())
            .filter(|i| (first + *i as i32 + 1).rem_euclid(12) == k)
            .map(|i| deltas[i])
            .collect();
        mean(&same) - overall
    };
    let last = first + fin.len() as i32 - 1;
    let mut f = *fin.last().unwrap() as f64;
    (last + 1..=last + months)
        .map(|m| {
            f += trend + offset(m.rem_euclid(12));
            f.round() as i64
        })
        .collect()
}

/// `member`: one member's view (see `for_member`), else the family. `months`: window length, else all.
/// `cpi`: the series in euros of the latest month (constant euros), else as entered.
pub fn dashboard(
    d: &Data,
    family_name: &str,
    member: Option<i64>,
    months: Option<i32>,
    cpi: Option<&Cpi>,
) -> Dashboard {
    let classes = ASSET_CLASSES
        .iter()
        .zip(CLASS_LABELS)
        .map(|(k, l)| Labelled {
            key: (*k).into(),
            label: l.into(),
        })
        .collect();
    let empty = Dashboard {
        month: None,
        member_id: member,
        classes,
        series: vec![],
        matrix: None,
        cell_accounts: vec![],
        deltas: None,
        tree: None,
        equity: vec![],
        ceilings: vec![],
        investments: vec![],
        forecast: vec![],
    };
    // The family's months frame every view, so a member's charts line up with the family's.
    let Some((first, last)) = calc::month_range(d) else {
        return empty;
    };
    let view = member.map_or_else(|| d.clone(), |m| for_member(d, m));
    let start = months.map_or(first, |n| (last - n.max(1) + 1).max(first));

    let mut all: Vec<Point> = (first..=last).map(|m| point(&view, m)).collect();
    if let Some(t) = cpi {
        for (m, p) in (first..).zip(&mut all) {
            deflate(p, cpi::factor(t, m, last));
        }
    }
    let net = |m: i32| (m >= first).then(|| all[(m - first) as usize].net_cents);
    let series = (start..=last)
        .map(|m| {
            let mut p = all[(m - first) as usize].clone();
            p.mom_cents = net(m - 1).map(|b| p.net_cents - b);
            p.ytd_cents = net(ytd_base(m)).map(|b| p.net_cents - b);
            p
        })
        .collect();

    let matrix = calc::member_kind_matrix(&view, last);
    let mut cell_accounts = vec![];
    for mid in view.members.iter().filter_map(|p| p.id) {
        for a in view.accounts.iter().filter(|a| a.owners.contains(&mid)) {
            let Some(id) = a.id else { continue };
            cell_accounts.push(CellAccount {
                member_id: mid,
                kind: a.kind().key().into(),
                account_id: id,
                label: a.label.clone(),
                cents: member_share(a, mid, calc::account_balance(&view, id, last)),
            });
        }
    }
    let fin: Vec<i64> = all.iter().map(|p| p.financial_cents).collect();
    // shortcut: property and debt stay nominal in constant-euro mode (≈ euros of the last month); deflate if
    // long horizons ever matter.
    let forecast = forecast_financial(&fin, first, FORECAST_MONTHS)
        .into_iter()
        .zip(last + 1..)
        .map(|(financial, m)| {
            let mut p = calc::net_worth_at(&view, m);
            p.net_cents += financial - p.financial_cents;
            p.financial_cents = financial;
            p
        })
        .collect();
    let mut equity = calc::property_equity(&view);
    for e in &mut equity {
        e.points.retain(|p| mi(&p.month) >= start);
    }
    Dashboard {
        month: Some(ms(last)),
        series,
        matrix: Some(matrix),
        cell_accounts,
        deltas: Some(calc::monthly_delta_matrix(
            &view,
            last,
            (last - start + 1).min(12),
        )),
        tree: Some(calc::allocation_tree(&view, family_name, last)),
        equity,
        ceilings: calc::ceiling_fill(&view, last),
        investments: investments(&view, last),
        forecast,
        ..empty
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::{self, Family, Holding, Loan, Member, Property, Snapshot};
    use crate::demo;

    fn demo_data() -> Data {
        let mut c = db::open_in_memory().unwrap();
        demo::load(&mut c, "2026-09").unwrap();
        db::load_data(&c).unwrap()
    }

    #[test]
    fn family_view_matches_the_other_reads() {
        let d = demo_data();
        let all = dashboard(&d, "F", None, None, None);
        assert_eq!(all.series.len(), 18);
        let last = all.series.last().unwrap();
        let s = calc::dashboard_summary(&d, calc::resolve_month(&d, None));
        let nw = s.net_worth.unwrap();
        assert_eq!(last.net_cents, nw.net_cents);
        assert_eq!(last.mom_cents, Some(s.mom_cents));
        assert_eq!(last.ytd_cents, Some(s.ytd_cents));
        assert_eq!(
            all.series[0].mom_cents, None,
            "nothing to compare the first month with"
        );
        for p in &all.series {
            assert_eq!(
                p.classes.iter().sum::<i64>(),
                p.financial_cents + p.property_cents
            );
            let f = p.regulated_fill.unwrap();
            assert!(f > 0.0 && f < 1.0);
        }
        assert_eq!(all.tree.as_ref().unwrap().value_cents, last.financial_cents);

        let six = dashboard(&d, "F", None, Some(6), None);
        assert_eq!(six.series.len(), 6);
        assert_eq!(six.series.last(), all.series.last());
        assert_eq!(six.series[0].month, "2026-04");
        assert!(
            six.series[0].mom_cents.is_some(),
            "the window still compares with the month before"
        );
        assert_eq!(six.deltas.as_ref().unwrap().cols.len(), 6);
        assert_eq!(
            six.equity[0].points.iter().filter(|p| !p.projected).count(),
            6
        );
        assert_eq!(all.deltas.as_ref().unwrap().cols.len(), 12);
    }

    #[test]
    fn investments_split_value_into_deposits_and_gains() {
        let mut d = demo_data();
        let last = calc::month_range(&d).unwrap().1;
        let members: Vec<i64> = d.members.iter().filter_map(|p| p.id).take(2).collect();
        let pea = d.accounts.iter_mut().find(|a| a.kind == "pea").unwrap();
        pea.owners = members.clone(); // joint, to check the member split
        let id = pea.id.unwrap();
        let value = calc::account_balance(&d, id, last);
        d.deposits.push(db::Deposit {
            account_id: id,
            month: ms(last),
            total_cents: value - 100_000,
        });
        let all = dashboard(&d, "F", None, None, None);
        assert_eq!(all.investments.len(), 1);
        let i = &all.investments[0];
        assert_eq!((i.value_cents, i.gain_cents), (value, 100_000));
        assert!((i.gain_ratio.unwrap() - 100_000.0 / (value - 100_000) as f64).abs() < 1e-12);
        let p = all.series.last().unwrap();
        assert_eq!(
            (p.invested_value_cents, p.invested_cents),
            (value, value - 100_000)
        );
        assert_eq!(
            all.series[all.series.len() - 2].invested_cents,
            0,
            "not entered before"
        );

        let shares: i64 = members
            .iter()
            .map(|&o| dashboard(&d, "F", Some(o), None, None).investments[0].deposits_cents)
            .sum();
        assert_eq!(shares, value - 100_000, "joint account: shares add up");
    }

    #[test]
    fn forecast_follows_trend_and_season() {
        assert!(
            forecast_financial(&[1, 2], 0, 12).is_empty(),
            "too short to forecast"
        );
        // +100 a month, from January 2024
        let jan = 2024 * 12;
        let lin: Vec<i64> = (0..6).map(|i| 1000 + 100 * i).collect();
        assert_eq!(forecast_financial(&lin, jan, 3), vec![1600, 1700, 1800]);
        // two years of +100 a month, +1300 in December: the coming December stands out again
        let mut v = vec![0i64];
        for m in jan + 1..jan + 25 {
            let d = if m.rem_euclid(12) == 11 { 1300 } else { 100 };
            v.push(v.last().unwrap() + d);
        }
        let f = forecast_financial(&v, jan, 12);
        let mut prev = *v.last().unwrap();
        let steps: Vec<i64> = f.iter().map(|&x| (x - prev, prev = x).0).collect();
        // forecast starts in February 2026: December is the 11th step
        assert_eq!(steps[10], 1300);
        assert!(
            steps.iter().enumerate().all(|(i, &d)| i == 10 || d == 100),
            "{steps:?}"
        );
    }

    #[test]
    fn dashboard_forecasts_twelve_months_after_the_last() {
        let d = demo_data();
        let all = dashboard(&d, "F", None, Some(6), None);
        assert_eq!(all.forecast.len(), FORECAST_MONTHS as usize);
        let last = mi(all.month.as_ref().unwrap());
        for (i, p) in all.forecast.iter().enumerate() {
            assert_eq!(mi(&p.month), last + 1 + i as i32);
            assert_eq!(
                p.net_cents,
                p.financial_cents + p.property_cents - p.debt_cents
            );
        }
        assert!(
            all.forecast[11].debt_cents < all.series.last().unwrap().debt_cents,
            "the loan keeps being repaid"
        );
    }

    #[test]
    fn constant_euros_restate_the_past_in_euros_of_the_last_month() {
        let d = demo_data();
        let nominal = dashboard(&d, "F", None, None, None);
        let (first, last) = calc::month_range(&d).unwrap();
        // prices double over the window, linearly
        let t: Cpi = (first..=last)
            .map(|m| (m, 1.0 + (m - first) as f64 / (last - first) as f64))
            .collect();
        let real = dashboard(&d, "F", None, None, Some(&t));
        let (n, r) = (&nominal.series, &real.series);
        assert_eq!(r[0].net_cents, n[0].net_cents * 2);
        let (nl, rl) = (n.last().unwrap(), r.last().unwrap());
        assert_eq!((rl.net_cents, &rl.classes), (nl.net_cents, &nl.classes));
        assert_eq!(r[1].mom_cents, Some(r[1].net_cents - r[0].net_cents));
        assert_eq!(r[1].regulated_fill, n[1].regulated_fill);
    }

    #[test]
    fn member_filter_splits_every_chart() {
        let d = demo_data();
        let fam = dashboard(&d, "F", None, Some(12), None);
        let tree = fam.tree.as_ref().unwrap();
        let mut sum = 0;
        for p in &d.members {
            let id = p.id.unwrap();
            let v = dashboard(&d, "F", Some(id), Some(12), None);
            let last = v.series.last().unwrap();
            assert_eq!(v.series.len(), 12, "same months as the family");
            assert_eq!((last.property_cents, last.debt_cents), (0, 0));
            assert!(v.equity.is_empty());
            let node = tree.children.iter().find(|n| n.id == Some(id)).unwrap();
            assert_eq!(last.financial_cents, node.value_cents);
            assert_eq!(v.tree.as_ref().unwrap().value_cents, node.value_cents);
            let m = v.matrix.as_ref().unwrap();
            assert_eq!(m.rows.len(), 1);
            assert_eq!(m.row_totals[0], last.financial_cents);
            assert_eq!(
                v.cell_accounts.iter().map(|c| c.cents).sum::<i64>(),
                m.row_totals[0]
            );
            let owned = d.accounts.iter().filter(|a| a.owners.contains(&id)).count();
            assert_eq!(v.deltas.as_ref().unwrap().rows.len(), owned);
            // The deltas of the window add up to the change of the member's financial assets.
            let first = &v.series[0];
            let dsum: i64 = v.deltas.as_ref().unwrap().col_totals.iter().sum();
            assert_eq!(
                dsum,
                last.financial_cents - first.financial_cents + first.mom_cents.unwrap()
            );
            sum += last.financial_cents;
        }
        assert_eq!(
            sum,
            fam.series.last().unwrap().financial_cents,
            "joint shares add up exactly"
        );
        // Claire and Thomas share the joint account; Léa only has her Livret A.
        let lea = d.members.iter().find(|m| m.name == "Léa").unwrap().id;
        let v = dashboard(&d, "F", lea, None, None);
        assert_eq!(v.ceilings.len(), 1);
        assert_eq!(v.cell_accounts.len(), 1);
    }

    #[test]
    fn empty_data() {
        let v = dashboard(&Data::default(), "F", None, Some(6), None);
        assert!(v.month.is_none() && v.series.is_empty() && v.tree.is_none());
    }

    /// 4 members, 10 accounts × 3 holdings = 30 holdings, 60 months, a property and its loan.
    pub(crate) fn big_data() -> Data {
        let kinds = [
            ("compte_courant", vec![1, 2], "liquidites"),
            ("livret_a", vec![1], "epargne_reglementee"),
            ("livret_a", vec![2], "epargne_reglementee"),
            ("ldds", vec![2], "epargne_reglementee"),
            ("livret_a", vec![3], "epargne_reglementee"),
            ("pea", vec![1], "actions"),
            ("assurance_vie", vec![2], "fonds_euros"),
            ("cto", vec![1, 2], "actions"),
            ("per", vec![2], "actions"),
            ("crypto", vec![4], "crypto"),
        ];
        let mut d = Data {
            members: ["Anne", "Paul", "Zoé", "Hugo"]
                .iter()
                .enumerate()
                .map(|(i, n)| Member {
                    id: Some(i as i64 + 1),
                    name: (*n).into(),
                    birth_year: None,
                    color: "#0571b0".into(),
                })
                .collect(),
            ..Data::default()
        };
        for (i, (kind, owners, class)) in kinds.iter().enumerate() {
            let aid = i as i64 + 1;
            d.accounts.push(Account {
                id: Some(aid),
                kind: (*kind).into(),
                label: format!("Compte {aid}"),
                institution: String::new(),
                opened_on: "2020-01-01".into(),
                closed_on: None,
                owners: owners.clone(),
            });
            for j in 0..3 {
                let hid = aid * 10 + j;
                d.holdings.push(Holding {
                    id: Some(hid),
                    account_id: aid,
                    label: format!("Support {hid}"),
                    asset_class: (*class).into(),
                });
                for m in 0..60 {
                    d.snapshots.push(Snapshot {
                        holding_id: hid,
                        month: ms(mi("2021-10") + m),
                        balance_cents: 100_000 + hid * 1_000 + (m as i64) * 7_919 % 50_000,
                        units_milli: None,
                        confirmed: true,
                    });
                }
            }
        }
        d.properties.push(Property {
            id: Some(1),
            label: "Maison".into(),
            purchase_price_cents: 40_000_000,
            purchase_date: "2021-06-01".into(),
            share_pct: 100,
            annual_growth_bp: 0,
        });
        d.loans.push(Loan {
            id: Some(1),
            property_id: Some(1),
            label: "Prêt".into(),
            principal_cents: 30_000_000,
            annual_rate_bp: 150,
            months: 240,
            start_month: "2021-06".into(),
            insurance_cents_per_month: 0,
        });
        d
    }

    #[test]
    fn five_years_thirty_holdings_is_fast() {
        let d = big_data();
        assert_eq!((d.holdings.len(), d.snapshots.len()), (30, 1800));
        let t = std::time::Instant::now();
        let all = dashboard(&d, "F", None, None, None);
        let one = dashboard(&d, "F", Some(2), None, None);
        let ms = t.elapsed().as_millis();
        assert_eq!(all.series.len(), 60);
        assert_eq!(one.series.len(), 60);
        assert_eq!(all.deltas.as_ref().unwrap().rows.len(), 10);
        // The whole dashboard must render in under 1 s; two Rust reads stay within it even in an
        // unoptimised test build (release: about 20 ms).
        eprintln!("two dashboards (5 y × 30 holdings): {ms} ms");
        assert!(ms < 1000, "two dashboards took {ms} ms");
    }

    /// Writes the JSON the UI receives, for headless UI runs: `DUMP_DIR=… cargo test dump -- --ignored`.
    #[test]
    #[ignore]
    fn dump_fixtures() {
        let dir = std::env::var("DUMP_DIR").expect("DUMP_DIR");
        let write = |name: &str, family: &str, d: &Data| {
            let mut dash = serde_json::Map::new();
            let ids = std::iter::once(None).chain(d.members.iter().map(|m| m.id));
            for member in ids {
                for months in [Some(6), Some(12), Some(36), None] {
                    let key = format!(
                        "{}|{}",
                        member.map_or("all".into(), |m| m.to_string()),
                        months.map_or("all".into(), |n| n.to_string())
                    );
                    let v = dashboard(d, family, member, months, None);
                    dash.insert(key, serde_json::to_value(v).unwrap());
                }
            }
            let fam = Family {
                id: Some(1),
                name: family.into(),
                created_at: None,
                is_demo: name == "demo",
            };
            let out = serde_json::json!({
                "get_family": fam,
                "list_members": d.members,
                "list_accounts": d.accounts,
                "dashboard": dash,
                "list_properties": d.properties,
                "list_valuations": d.valuations,
                "list_loans": d.loans,
                "valuation_timeline": d.properties.iter().filter_map(|p| p.id).map(|id| {
                    let last = calc::month_range(d).map_or(0, |r| r.1);
                    (id.to_string(), calc::valuation_timeline(d, id, last, 12))
                }).collect::<std::collections::HashMap<_, _>>(),
                "property_equity_series": calc::property_equity(d),
                "amortization_schedule": d.loans.iter().filter_map(|l| {
                    Some((l.id?.to_string(), calc::amortization_schedule(l)))
                }).collect::<std::collections::HashMap<_, _>>(),
            });
            std::fs::write(format!("{dir}/fixture-{name}.json"), out.to_string()).unwrap();
        };
        write("demo", "Famille Martin (exemple)", &demo_data());
        write("big", "Famille Test (5 ans)", &big_data());
        // A second property, rented out and half owned, with its own loan.
        let mut multi = demo_data();
        multi.properties.push(db::Property {
            id: Some(99),
            label: "Studio locatif".into(),
            purchase_price_cents: 14_000_000,
            purchase_date: "2022-03-01".into(),
            share_pct: 50,
            annual_growth_bp: 120,
        });
        multi.loans.push(db::Loan {
            id: Some(99),
            property_id: Some(99),
            label: "Prêt studio".into(),
            principal_cents: 12_000_000,
            annual_rate_bp: 120,
            months: 240,
            start_month: "2022-03".into(),
            insurance_cents_per_month: 1_800,
        });
        write("multi", "Famille Martin (exemple)", &multi);
        let mut short = demo_data();
        short.snapshots.retain(|s| s.month == "2026-09");
        short.valuations.retain(|v| v.month == "2026-09");
        write("onemonth", "Famille Martin (exemple)", &short);
    }
}
