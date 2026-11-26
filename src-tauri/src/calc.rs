//! Pure calculations over `db::Data`. All money is i64 cents; the frontend only draws the results.

use crate::db::{Account, Data, Loan, Snapshot};
use crate::presets::AccountKind;
use serde::Serialize;

// ---------- months: 'YYYY-MM' <-> index (year * 12 + month - 1) ----------

/// Months are validated on write, so a malformed one can only come from a hand-edited DB: it maps to 0.
pub fn mi(m: &str) -> i32 {
    let y: i32 = m.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mo: i32 = m.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1);
    y * 12 + mo - 1
}

pub fn ms(i: i32) -> String {
    format!("{:04}-{:02}", i.div_euclid(12), i.rem_euclid(12) + 1)
}

/// Index of December of the previous year (year-to-date base).
pub(crate) fn ytd_base(i: i32) -> i32 {
    i - i.rem_euclid(12) - 1
}

/// First and last month that has any entered data (snapshots or valuations).
pub fn month_range(d: &Data) -> Option<(i32, i32)> {
    let months = d
        .snapshots
        .iter()
        .map(|s| mi(&s.month))
        .chain(d.valuations.iter().map(|v| mi(&v.month)));
    months.fold(None, |r, m| match r {
        None => Some((m, m)),
        Some((a, b)) => Some((a.min(m), b.max(m))),
    })
}

/// `m` if given, else the latest month with data.
pub fn resolve_month(d: &Data, m: Option<&str>) -> Option<i32> {
    m.map(mi).or_else(|| month_range(d).map(|r| r.1))
}

// ---------- balances with carry-forward ----------

pub(crate) fn closed_before(a: &Account, m: i32) -> bool {
    a.closed_on
        .as_deref()
        .is_some_and(|c| mi(&c[..7.min(c.len())]) < m)
}

/// Last known balance at or before `m`; 0 before the first snapshot or after the account closed.
pub fn holding_balance(d: &Data, holding_id: i64, m: i32) -> i64 {
    let h = d.holdings.iter().find(|h| h.id == Some(holding_id));
    let closed = h
        .and_then(|h| d.accounts.iter().find(|a| a.id == Some(h.account_id)))
        .is_some_and(|a| closed_before(a, m));
    if closed {
        return 0;
    }
    last_snapshot(d, holding_id, m).map_or(0, |s| s.balance_cents)
}

/// Latest snapshot of a holding at or before `m`.
fn last_snapshot(d: &Data, holding_id: i64, m: i32) -> Option<&Snapshot> {
    d.snapshots
        .iter()
        .filter(|s| s.holding_id == holding_id && mi(&s.month) <= m)
        .max_by_key(|s| mi(&s.month))
}

/// « Total versé » at `m`: the latest entry at or before `m`; None if never entered or closed before `m`.
pub fn account_deposits(d: &Data, account_id: i64, m: i32) -> Option<i64> {
    let a = d.accounts.iter().find(|a| a.id == Some(account_id))?;
    if closed_before(a, m) {
        return None;
    }
    d.deposits
        .iter()
        .filter(|x| x.account_id == account_id && mi(&x.month) <= m)
        .max_by_key(|x| mi(&x.month))
        .map(|x| x.total_cents)
}

pub fn account_balance(d: &Data, account_id: i64, m: i32) -> i64 {
    d.holdings
        .iter()
        .filter(|h| h.account_id == account_id)
        .filter_map(|h| h.id)
        .map(|h| holding_balance(d, h, m))
        .sum()
}

/// Equal split of `total` among `n` owners; the first `total % n` owners get one extra cent so the parts
/// always sum to `total`.
pub(crate) fn split(total: i64, n: usize, k: usize) -> i64 {
    let n = n as i64;
    total.div_euclid(n) + i64::from((k as i64) < total.rem_euclid(n))
}

/// Member's share of an account (0 if not an owner).
pub(crate) fn member_share(a: &Account, member_id: i64, value: i64) -> i64 {
    // shortcut: equal split, add custom ownership % if asked
    a.owners
        .iter()
        .position(|&o| o == member_id)
        .map_or(0, |k| split(value, a.owners.len(), k))
}

pub fn member_balance(d: &Data, member_id: i64, m: i32) -> i64 {
    d.accounts
        .iter()
        .filter_map(|a| Some(member_share(a, member_id, account_balance(d, a.id?, m))))
        .sum()
}

pub fn financial_assets(d: &Data, m: i32) -> i64 {
    d.holdings
        .iter()
        .filter_map(|h| h.id)
        .map(|h| holding_balance(d, h, m))
        .sum()
}

/// Full market value of a property: last valuation, else purchase price once bought.
pub fn property_value(d: &Data, property_id: i64, m: i32) -> i64 {
    property_point(d, property_id, m).0
}

/// Value at `m` and where it comes from. Anchors are the purchase price (purchase month) and every
/// valuation: straight line between two anchors, `annual_growth_bp` compounded after the last one.
/// Origin: "estimee" (entered that month), "interpolee", "projetee" (growth rate), "reportee" (flat).
fn property_point(d: &Data, property_id: i64, m: i32) -> (i64, &'static str) {
    let Some(p) = d.properties.iter().find(|p| p.id == Some(property_id)) else {
        return (0, "reportee");
    };
    let bought = mi(&p.purchase_date[..7.min(p.purchase_date.len())]);
    let mut anchors: Vec<(i32, i64)> = d
        .valuations
        .iter()
        .filter(|v| v.property_id == property_id)
        .map(|v| (mi(&v.month), v.value_cents))
        .collect();
    if !anchors.iter().any(|a| a.0 == bought) {
        anchors.push((bought, p.purchase_price_cents));
    }
    anchors.sort_unstable();
    let i = anchors.partition_point(|a| a.0 <= m);
    let Some(&(m0, v0)) = i.checked_sub(1).map(|i| &anchors[i]) else {
        return (0, "reportee");
    };
    let entered = |o| match d
        .valuations
        .iter()
        .any(|v| v.property_id == property_id && mi(&v.month) == m)
    {
        true => "estimee",
        false => o,
    };
    match anchors.get(i) {
        Some(&(m1, v1)) => {
            let step = (v1 - v0) as f64 * (m - m0) as f64 / (m1 - m0) as f64;
            (v0 + step.round() as i64, entered("interpolee"))
        }
        None if p.annual_growth_bp == 0 => (v0, entered("reportee")),
        None => {
            let g = (1.0 + p.annual_growth_bp as f64 / 10_000.0).powf((m - m0) as f64 / 12.0);
            ((v0 as f64 * g).round() as i64, entered("projetee"))
        }
    }
}

/// Family's part of the property value (value × share_pct, rounded to the cent).
pub fn property_share_value(d: &Data, property_id: i64, m: i32) -> i64 {
    let pct = d
        .properties
        .iter()
        .find(|p| p.id == Some(property_id))
        .map_or(0, |p| p.share_pct);
    (property_value(d, property_id, m) * pct + 50).div_euclid(100)
}

// ---------- loans ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ScheduleRow {
    pub month: String,
    /// Interest + capital of this instalment (the last one absorbs rounding), without insurance.
    pub payment_cents: i64,
    pub interest_cents: i64,
    pub principal_cents: i64,
    pub outstanding_cents: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Schedule {
    /// Instalment without insurance.
    pub payment_cents: i64,
    pub insurance_cents: i64,
    pub rows: Vec<ScheduleRow>,
}

/// Fixed-rate schedule. Instalment k (1-based) is due `start_month + k`. The last instalment absorbs
/// rounding so outstanding capital ends at exactly 0.
pub fn amortization_schedule(l: &Loan) -> Schedule {
    let n = l.months.max(1);
    let p = l.principal_cents;
    let r = l.annual_rate_bp as f64 / 10_000.0 / 12.0;
    let payment = if r == 0.0 {
        (p as f64 / n as f64).round() as i64
    } else {
        (p as f64 * r / (1.0 - (1.0 + r).powi(-(n as i32)))).round() as i64
    };
    let start = mi(&l.start_month);
    let mut outstanding = p;
    let rows = (1..=n)
        .map(|k| {
            let interest = (outstanding as f64 * r).round() as i64;
            let principal = if k == n {
                outstanding
            } else {
                (payment - interest).min(outstanding)
            };
            outstanding -= principal;
            ScheduleRow {
                month: ms(start + k as i32),
                payment_cents: interest + principal,
                interest_cents: interest,
                principal_cents: principal,
                outstanding_cents: outstanding,
            }
        })
        .collect();
    Schedule {
        payment_cents: payment,
        insurance_cents: l.insurance_cents_per_month,
        rows,
    }
}

/// Capital still owed at the end of month `m`: 0 before disbursement, principal in the disbursement month.
pub fn loan_outstanding(l: &Loan, m: i32) -> i64 {
    let start = mi(&l.start_month);
    if m < start {
        return 0;
    }
    let k = (m - start) as usize;
    if k == 0 {
        return l.principal_cents;
    }
    amortization_schedule(l)
        .rows
        .get(k - 1)
        .map_or(0, |r| r.outstanding_cents)
}

pub fn debt(d: &Data, m: i32) -> i64 {
    d.loans.iter().map(|l| loan_outstanding(l, m)).sum()
}

// ---------- 1. net worth ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct NetWorthPoint {
    pub month: String,
    pub financial_cents: i64,
    pub property_cents: i64,
    pub debt_cents: i64,
    pub net_cents: i64,
}

pub fn net_worth_at(d: &Data, m: i32) -> NetWorthPoint {
    let financial = financial_assets(d, m);
    let property: i64 = d
        .properties
        .iter()
        .filter_map(|p| p.id)
        .map(|p| property_share_value(d, p, m))
        .sum();
    let debt = debt(d, m);
    NetWorthPoint {
        month: ms(m),
        financial_cents: financial,
        property_cents: property,
        debt_cents: debt,
        net_cents: financial + property - debt,
    }
}

pub fn net_worth_by_month(d: &Data) -> Vec<NetWorthPoint> {
    month_range(d).map_or(vec![], |(a, b)| {
        (a..=b).map(|m| net_worth_at(d, m)).collect()
    })
}

// ---------- 3. property equity ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct EquityPoint {
    pub month: String,
    /// Family's share of the value.
    pub value_cents: i64,
    pub outstanding_cents: i64,
    pub equity_cents: i64,
    /// After the last month with data: value from the growth rate, loan from its schedule.
    pub projected: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PropertyEquity {
    pub property_id: i64,
    pub label: String,
    pub points: Vec<EquityPoint>,
}

pub fn property_equity(d: &Data) -> Vec<PropertyEquity> {
    let Some((a, b)) = month_range(d) else {
        return vec![];
    };
    d.properties
        .iter()
        .filter_map(|p| {
            let id = p.id?;
            // Project until the property's last loan is repaid (30 years at most), else 10 years.
            let loan_end = d
                .loans
                .iter()
                .filter(|l| l.property_id == Some(id))
                .map(|l| mi(&l.start_month) + l.months as i32)
                .max();
            let end = loan_end.map_or(b + 120, |e| e.min(b + 360)).max(b);
            let points = (a..=end)
                .map(|m| {
                    let value = property_share_value(d, id, m);
                    let owed: i64 = d
                        .loans
                        .iter()
                        .filter(|l| l.property_id == Some(id))
                        .map(|l| loan_outstanding(l, m))
                        .sum();
                    EquityPoint {
                        month: ms(m),
                        value_cents: value,
                        outstanding_cents: owed,
                        equity_cents: value - owed,
                        projected: m > b,
                    }
                })
                .collect();
            Some(PropertyEquity {
                property_id: id,
                label: p.label.clone(),
                points,
            })
        })
        .collect()
}

// ---------- 4. variations ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Variation {
    /// "holding" | "account" | "member" | "total" (total = net worth).
    pub scope: &'static str,
    pub id: Option<i64>,
    pub label: String,
    pub value_cents: i64,
    pub mom_cents: i64,
    pub ytd_cents: i64,
}

fn variation(
    scope: &'static str,
    id: Option<i64>,
    label: &str,
    m: i32,
    f: impl Fn(i32) -> i64,
) -> Variation {
    let v = f(m);
    Variation {
        scope,
        id,
        label: label.to_string(),
        value_cents: v,
        mom_cents: v - f(m - 1),
        ytd_cents: v - f(ytd_base(m)),
    }
}

pub fn variations(d: &Data, m: i32) -> Vec<Variation> {
    let holdings = d.holdings.iter().filter_map(|h| {
        let id = h.id?;
        Some(variation("holding", Some(id), &h.label, m, |x| {
            holding_balance(d, id, x)
        }))
    });
    let accounts = d.accounts.iter().filter_map(|a| {
        let id = a.id?;
        Some(variation("account", Some(id), &a.label, m, |x| {
            account_balance(d, id, x)
        }))
    });
    let members = d.members.iter().filter_map(|p| {
        let id = p.id?;
        Some(variation("member", Some(id), &p.name, m, |x| {
            member_balance(d, id, x)
        }))
    });
    let total = std::iter::once(variation("total", None, "Patrimoine net", m, |x| {
        net_worth_at(d, x).net_cents
    }));
    holdings
        .chain(accounts)
        .chain(members)
        .chain(total)
        .collect()
}

// ---------- 5. ceilings ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CeilingFill {
    pub account_id: i64,
    pub label: String,
    pub kind: String,
    pub balance_cents: i64,
    pub ceiling_cents: i64,
    pub remaining_cents: i64,
    /// balance / ceiling (can exceed 1 when interest pushes a livret over its ceiling).
    pub fill_ratio: f64,
}

/// PEA and PEA-PME are measured on « total versé » (the legal ceiling), on value until it is entered.
pub fn ceiling_fill(d: &Data, m: i32) -> Vec<CeilingFill> {
    d.accounts
        .iter()
        .filter(|a| !closed_before(a, m))
        .filter_map(|a| {
            let id = a.id?;
            let ceiling = a.kind().preset().ceiling_cents?;
            let pea = |id| account_deposits(d, id, m).unwrap_or_else(|| account_balance(d, id, m));
            let mut balance = match a.kind() {
                AccountKind::Pea | AccountKind::PeaPme => pea(id),
                _ => account_balance(d, id, m),
            };
            if a.kind() == AccountKind::PeaPme {
                // The PEA-PME ceiling is shared with the PEA of the same holder.
                balance += d
                    .accounts
                    .iter()
                    .filter(|p| p.kind() == AccountKind::Pea && !closed_before(p, m))
                    .filter(|p| p.owners.iter().any(|o| a.owners.contains(o)))
                    .filter_map(|p| Some(pea(p.id?)))
                    .sum::<i64>();
            }
            Some(CeilingFill {
                account_id: id,
                label: a.label.clone(),
                kind: a.kind.clone(),
                balance_cents: balance,
                ceiling_cents: ceiling,
                remaining_cents: (ceiling - balance).max(0),
                fill_ratio: balance as f64 / ceiling as f64,
            })
        })
        .collect()
}

// ---------- monthly entry grid ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct EntryRow {
    pub holding_id: i64,
    pub holding_label: String,
    pub account_id: i64,
    pub account_label: String,
    pub kind: String,
    pub owners: Vec<i64>,
    /// Number of holdings in the account (> 1: the grid shows an account sub-header).
    pub holding_count: usize,
    /// Last known balance before `m` (carried forward), None if never entered.
    pub prev_cents: Option<i64>,
    /// Balance entered for `m`.
    pub cents: Option<i64>,
    /// false when `cents` was copied from the previous month and not yet checked.
    pub confirmed: bool,
    /// Regulated savings ceiling (livrets, PEL, CEL). Not the PEA: its ceiling is on deposits, not value.
    pub ceiling_cents: Option<i64>,
    /// Investment account: the grid asks for its « total versé ».
    pub tracks_deposits: bool,
    /// Account's « total versé » entered for `m`.
    pub deposits_cents: Option<i64>,
    /// Account's « total versé » before `m` (carried forward), None if never entered.
    pub prev_deposits_cents: Option<i64>,
}

/// One row per holding of every account not closed before `m`, in account then holding order.
pub fn entry_grid(d: &Data, m: i32) -> Vec<EntryRow> {
    d.accounts
        .iter()
        .filter(|a| !closed_before(a, m))
        .flat_map(|a| {
            let hs: Vec<_> = d
                .holdings
                .iter()
                .filter(|h| Some(h.account_id) == a.id)
                .collect();
            let p = a.kind().preset();
            let ceiling = p
                .ceiling_cents
                .filter(|_| p.default_asset_class == "epargne_reglementee");
            hs.iter()
                .filter_map(|h| {
                    let id = h.id?;
                    let cur = d
                        .snapshots
                        .iter()
                        .find(|s| s.holding_id == id && mi(&s.month) == m);
                    Some(EntryRow {
                        holding_id: id,
                        holding_label: h.label.clone(),
                        account_id: h.account_id,
                        account_label: a.label.clone(),
                        kind: a.kind.clone(),
                        owners: a.owners.clone(),
                        holding_count: hs.len(),
                        prev_cents: last_snapshot(d, id, m - 1).map(|s| s.balance_cents),
                        cents: cur.map(|s| s.balance_cents),
                        confirmed: cur.is_some_and(|s| s.confirmed),
                        ceiling_cents: ceiling,
                        tracks_deposits: p.tracks_deposits,
                        deposits_cents: d
                            .deposits
                            .iter()
                            .find(|x| Some(x.account_id) == a.id && mi(&x.month) == m)
                            .map(|x| x.total_cents),
                        prev_deposits_cents: account_deposits(d, h.account_id, m - 1),
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ValuationPoint {
    pub month: String,
    /// Full value, see `property_point`.
    pub value_cents: i64,
    /// "estimee" | "interpolee" | "projetee" | "reportee".
    pub origin: &'static str,
}

/// The `months` months up to `m`, newest first.
pub fn valuation_timeline(d: &Data, property_id: i64, m: i32, months: i32) -> Vec<ValuationPoint> {
    (0..months.max(1))
        .map(|k| m - k)
        .map(|x| {
            let (value_cents, origin) = property_point(d, property_id, x);
            ValuationPoint {
                month: ms(x),
                value_cents,
                origin,
            }
        })
        .collect()
}

// ---------- 6. allocation tree ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Node {
    /// "family" | "member" | "account" | "holding"
    pub level: &'static str,
    pub id: Option<i64>,
    pub label: String,
    pub value_cents: i64,
    pub children: Vec<Node>,
}

/// family → member → account → holding, financial assets only. A joint account appears under each owner
/// with its equal share; accounts without an owner go under "Sans titulaire".
pub fn allocation_tree(d: &Data, family_name: &str, m: i32) -> Node {
    let account_node = |a: &Account, member: Option<i64>| -> Option<Node> {
        let id = a.id?;
        let part = |v: i64| member.map_or(v, |mid| member_share(a, mid, v));
        let children: Vec<Node> = d
            .holdings
            .iter()
            .filter(|h| h.account_id == id)
            .filter_map(|h| {
                Some(Node {
                    level: "holding",
                    id: h.id,
                    label: h.label.clone(),
                    value_cents: part(holding_balance(d, h.id?, m)),
                    children: vec![],
                })
            })
            .collect();
        Some(Node {
            level: "account",
            id: Some(id),
            label: a.label.clone(),
            value_cents: children.iter().map(|c| c.value_cents).sum(),
            children,
        })
    };
    let member_node = |id: Option<i64>, label: &str, accounts: Vec<Node>| Node {
        level: "member",
        id,
        label: label.to_string(),
        value_cents: accounts.iter().map(|c| c.value_cents).sum(),
        children: accounts,
    };
    let mut members: Vec<Node> = d
        .members
        .iter()
        .filter_map(|p| {
            let mid = p.id?;
            let accs = d
                .accounts
                .iter()
                .filter(|a| a.owners.contains(&mid))
                .filter_map(|a| account_node(a, Some(mid)));
            Some(member_node(p.id, &p.name, accs.collect()))
        })
        .collect();
    let orphans: Vec<Node> = d
        .accounts
        .iter()
        .filter(|a| a.owners.is_empty())
        .filter_map(|a| account_node(a, None))
        .collect();
    if !orphans.is_empty() {
        members.push(member_node(None, "Sans titulaire", orphans));
    }
    Node {
        level: "family",
        id: None,
        label: family_name.to_string(),
        value_cents: members.iter().map(|c| c.value_cents).sum(),
        children: members,
    }
}

// ---------- ready-to-draw matrices ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Labelled {
    pub key: String,
    pub label: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Matrix {
    pub rows: Vec<Labelled>,
    pub cols: Vec<Labelled>,
    /// cells[row][col], cents.
    pub cells: Vec<Vec<i64>>,
    pub row_totals: Vec<i64>,
    pub col_totals: Vec<i64>,
}

fn matrix(rows: Vec<Labelled>, cols: Vec<Labelled>, cells: Vec<Vec<i64>>) -> Matrix {
    let row_totals = cells.iter().map(|r| r.iter().sum()).collect();
    let col_totals = (0..cols.len())
        .map(|j| cells.iter().map(|r| r[j]).sum())
        .collect();
    Matrix {
        rows,
        cols,
        cells,
        row_totals,
        col_totals,
    }
}

/// Members × account kinds (only kinds in use), balances at `m`.
pub fn member_kind_matrix(d: &Data, m: i32) -> Matrix {
    let kinds: Vec<AccountKind> = AccountKind::ALL
        .into_iter()
        .filter(|k| d.accounts.iter().any(|a| a.kind() == *k))
        .collect();
    let members: Vec<_> = d.members.iter().filter_map(|p| Some((p.id?, p))).collect();
    let cells = members
        .iter()
        .map(|(mid, _)| {
            kinds
                .iter()
                .map(|k| {
                    d.accounts
                        .iter()
                        .filter(|a| a.kind() == *k)
                        .filter_map(|a| Some(member_share(a, *mid, account_balance(d, a.id?, m))))
                        .sum()
                })
                .collect()
        })
        .collect();
    matrix(
        members
            .iter()
            .map(|(id, p)| Labelled {
                key: id.to_string(),
                label: p.name.clone(),
            })
            .collect(),
        kinds
            .iter()
            .map(|k| Labelled {
                key: k.key().into(),
                label: k.preset().label.into(),
            })
            .collect(),
        cells,
    )
}

/// Accounts × months, month-over-month change in cents, for the last `months` months up to `m`.
pub fn monthly_delta_matrix(d: &Data, m: i32, months: i32) -> Matrix {
    let cols: Vec<i32> = (m - months.max(1) + 1..=m).collect();
    let accounts: Vec<_> = d.accounts.iter().filter_map(|a| Some((a.id?, a))).collect();
    let cells = accounts
        .iter()
        .map(|(id, _)| {
            cols.iter()
                .map(|&c| account_balance(d, *id, c) - account_balance(d, *id, c - 1))
                .collect()
        })
        .collect();
    matrix(
        accounts
            .iter()
            .map(|(id, a)| Labelled {
                key: id.to_string(),
                label: a.label.clone(),
            })
            .collect(),
        cols.iter()
            .map(|&c| Labelled {
                key: ms(c),
                label: ms(c),
            })
            .collect(),
        cells,
    )
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Summary {
    /// None when nothing has been entered yet.
    pub month: Option<String>,
    pub net_worth: Option<NetWorthPoint>,
    pub mom_cents: i64,
    pub ytd_cents: i64,
    pub member_count: usize,
    pub account_count: usize,
    pub property_count: usize,
    pub loan_count: usize,
}

pub fn dashboard_summary(d: &Data, m: Option<i32>) -> Summary {
    let total = m.map(|m| variation("total", None, "", m, |x| net_worth_at(d, x).net_cents));
    Summary {
        month: m.map(ms),
        net_worth: m.map(|m| net_worth_at(d, m)),
        mom_cents: total.as_ref().map_or(0, |t| t.mom_cents),
        ytd_cents: total.as_ref().map_or(0, |t| t.ytd_cents),
        member_count: d.members.len(),
        account_count: d.accounts.len(),
        property_count: d.properties.len(),
        loan_count: d.loans.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Deposit, Holding, Member, Property, PropertyValuation, Snapshot};

    fn loan(principal: i64, bp: i64, months: i64, start: &str) -> Loan {
        Loan {
            id: Some(1),
            property_id: Some(1),
            label: "Prêt".into(),
            principal_cents: principal,
            annual_rate_bp: bp,
            months,
            start_month: start.into(),
            insurance_cents_per_month: 0,
        }
    }

    fn acc(id: i64, kind: &str, owners: Vec<i64>) -> Account {
        Account {
            id: Some(id),
            kind: kind.into(),
            label: format!("A{id}"),
            institution: String::new(),
            opened_on: "2020-01-01".into(),
            closed_on: None,
            owners,
        }
    }

    fn snap(h: i64, m: &str, c: i64) -> Snapshot {
        Snapshot {
            holding_id: h,
            month: m.into(),
            balance_cents: c,
            units_milli: None,
            confirmed: true,
        }
    }

    fn hold(id: i64, account: i64) -> Holding {
        Holding {
            id: Some(id),
            account_id: account,
            label: format!("H{id}"),
            asset_class: "autre".into(),
        }
    }

    /// Alice (1) + Bob (2); joint Livret A (acc 1, holding 1), Alice's PEA (acc 2) and PEA-PME (acc 3),
    /// a 50 % property with a loan.
    fn sample() -> Data {
        Data {
            members: vec![
                Member {
                    id: Some(1),
                    name: "Alice".into(),
                    birth_year: None,
                    color: "#000".into(),
                },
                Member {
                    id: Some(2),
                    name: "Bob".into(),
                    birth_year: None,
                    color: "#fff".into(),
                },
            ],
            accounts: vec![
                acc(1, "livret_a", vec![1, 2]),
                acc(2, "pea", vec![1]),
                acc(3, "pea_pme", vec![1]),
            ],
            holdings: vec![hold(1, 1), hold(2, 2), hold(3, 3)],
            snapshots: vec![
                snap(1, "2025-12", 1_000_001),
                snap(1, "2026-02", 1_200_001),
                snap(2, "2025-12", 10_000_000),
                snap(3, "2026-01", 5_000_000),
            ],
            deposits: vec![],
            properties: vec![Property {
                id: Some(1),
                label: "Maison".into(),
                purchase_price_cents: 30_000_000,
                purchase_date: "2020-06-10".into(),
                share_pct: 50,
                annual_growth_bp: 0,
            }],
            valuations: vec![PropertyValuation {
                property_id: 1,
                month: "2026-02".into(),
                value_cents: 32_000_000,
            }],
            loans: vec![loan(20_000_000, 350, 240, "2020-06")],
        }
    }

    #[test]
    fn months() {
        assert_eq!(ms(mi("2026-01")), "2026-01");
        assert_eq!(ms(mi("2026-01") - 1), "2025-12");
        assert_eq!(ms(ytd_base(mi("2026-03"))), "2025-12");
        assert_eq!(ms(ytd_base(mi("2026-12"))), "2025-12");
    }

    #[test]
    fn amortization_known_case() {
        let s = amortization_schedule(&loan(20_000_000, 350, 240, "2020-01"));
        assert_eq!(s.payment_cents, 115_992); // 1 159,92 €
        assert_eq!(s.rows.len(), 240);
        assert_eq!(s.rows[0].month, "2020-02");
        assert_eq!(s.rows[0].interest_cents, 58_333); // 200 000 × 3,5 % / 12
        assert_eq!(s.rows[0].principal_cents, 115_992 - 58_333);
        assert!(s.rows[..239].iter().all(|r| r.payment_cents == 115_992));
        assert_eq!(s.rows[239].outstanding_cents, 0);
        let last = &s.rows[239];
        assert!(
            (last.principal_cents + last.interest_cents - 115_992).abs() < 300,
            "last instalment only absorbs rounding"
        );
        assert_eq!(
            s.rows.iter().map(|r| r.principal_cents).sum::<i64>(),
            20_000_000
        );
    }

    #[test]
    fn zero_rate_loan_and_outstanding() {
        let l = loan(120_000, 0, 12, "2026-01");
        assert_eq!(amortization_schedule(&l).payment_cents, 10_000);
        assert_eq!(loan_outstanding(&l, mi("2025-12")), 0);
        assert_eq!(loan_outstanding(&l, mi("2026-01")), 120_000);
        assert_eq!(loan_outstanding(&l, mi("2026-02")), 110_000);
        assert_eq!(loan_outstanding(&l, mi("2027-01")), 0);
        assert_eq!(loan_outstanding(&l, mi("2030-01")), 0);
    }

    #[test]
    fn net_worth_carries_forward() {
        let d = sample();
        let s = net_worth_by_month(&d);
        assert_eq!(
            s.iter().map(|p| p.month.as_str()).collect::<Vec<_>>(),
            ["2025-12", "2026-01", "2026-02"]
        );
        // Jan: Livret A carried from Dec, PEA carried, PEA-PME new.
        assert_eq!(s[1].financial_cents, 1_000_001 + 10_000_000 + 5_000_000);
        // Property: straight line from the purchase price (2020-06) to the valuation (68 months); × 50 %.
        assert_eq!(s[1].property_cents, 15_985_294);
        assert_eq!(s[2].property_cents, 16_000_000);
        let l = &d.loans[0];
        assert_eq!(s[2].debt_cents, loan_outstanding(l, mi("2026-02")));
        assert_eq!(
            s[2].net_cents,
            s[2].financial_cents + s[2].property_cents - s[2].debt_cents
        );

        let mut closed = d.clone();
        closed.accounts[0].closed_on = Some("2026-01-15".into());
        assert_eq!(account_balance(&closed, 1, mi("2026-01")), 1_000_001);
        assert_eq!(account_balance(&closed, 1, mi("2026-02")), 0);
    }

    #[test]
    fn equity() {
        let d = sample();
        let e = &property_equity(&d)[0];
        let last = e.points.iter().find(|p| p.month == "2026-02").unwrap();
        assert_eq!(last.value_cents, 16_000_000);
        assert_eq!(last.equity_cents, 16_000_000 - last.outstanding_cents);
        assert!(last.outstanding_cents > 0 && last.outstanding_cents < 20_000_000);
    }

    #[test]
    fn variations_mom_ytd() {
        let d = sample();
        let v = variations(&d, mi("2026-02"));
        let acc1 = v
            .iter()
            .find(|x| x.scope == "account" && x.id == Some(1))
            .unwrap();
        assert_eq!(
            (acc1.value_cents, acc1.mom_cents, acc1.ytd_cents),
            (1_200_001, 200_000, 200_000)
        );
        let bob = v
            .iter()
            .find(|x| x.scope == "member" && x.id == Some(2))
            .unwrap();
        assert_eq!(bob.value_cents, 600_000); // odd cent goes to the first owner
        let alice = v
            .iter()
            .find(|x| x.scope == "member" && x.id == Some(1))
            .unwrap();
        assert_eq!(alice.value_cents, 600_001 + 10_000_000 + 5_000_000);
        let pea_pme = v
            .iter()
            .find(|x| x.scope == "holding" && x.id == Some(3))
            .unwrap();
        assert_eq!((pea_pme.mom_cents, pea_pme.ytd_cents), (0, 5_000_000));
        let total = v.iter().find(|x| x.scope == "total").unwrap();
        assert_eq!(total.value_cents, net_worth_at(&d, mi("2026-02")).net_cents);
    }

    #[test]
    fn ceilings() {
        let d = sample();
        let c = ceiling_fill(&d, mi("2026-02"));
        let livret = c.iter().find(|x| x.account_id == 1).unwrap();
        assert_eq!(livret.ceiling_cents, 2_295_000);
        assert_eq!(livret.remaining_cents, 2_295_000 - 1_200_001);
        let pme = c.iter().find(|x| x.account_id == 3).unwrap();
        assert_eq!(
            pme.balance_cents, 15_000_000,
            "PEA-PME ceiling counts the holder's PEA"
        );
        assert!((pme.fill_ratio - 15.0 / 22.5).abs() < 1e-9);
    }

    #[test]
    fn deposits_carry_forward_and_drive_the_pea_ceiling() {
        let mut d = sample();
        let dep = |m: &str, c| Deposit {
            account_id: 2,
            month: m.into(),
            total_cents: c,
        };
        d.deposits = vec![dep("2025-12", 8_000_000), dep("2026-02", 9_000_000)];
        assert_eq!(account_deposits(&d, 2, mi("2025-11")), None);
        assert_eq!(account_deposits(&d, 2, mi("2026-01")), Some(8_000_000));
        assert_eq!(account_deposits(&d, 2, mi("2026-03")), Some(9_000_000));
        assert_eq!(account_deposits(&d, 3, mi("2026-03")), None);

        let g = entry_grid(&d, mi("2026-02"));
        let pea = g.iter().find(|r| r.account_id == 2).unwrap();
        assert!(pea.tracks_deposits);
        assert_eq!(
            (pea.prev_deposits_cents, pea.deposits_cents),
            (Some(8_000_000), Some(9_000_000))
        );
        assert!(!g[0].tracks_deposits, "Livret A");

        let c = ceiling_fill(&d, mi("2026-02"));
        let on = |id| c.iter().find(|x| x.account_id == id).unwrap().balance_cents;
        assert_eq!(on(2), 9_000_000, "PEA on deposits, not its 10 M value");
        assert_eq!(
            on(3),
            5_000_000 + 9_000_000,
            "PEA-PME: own value (no deposits) + PEA deposits"
        );
    }

    #[test]
    fn entry_grid_carries_forward_and_hides_closed() {
        let mut d = sample();
        d.snapshots.push(Snapshot {
            confirmed: false,
            ..snap(2, "2026-02", 10_500_000)
        });
        let g = entry_grid(&d, mi("2026-02"));
        assert_eq!(g.len(), 3);
        let livret = &g[0];
        // Jan has no snapshot: last month's balance is December's, carried forward.
        assert_eq!(livret.prev_cents, Some(1_000_001));
        assert_eq!((livret.cents, livret.confirmed), (Some(1_200_001), true));
        assert_eq!(livret.ceiling_cents, Some(2_295_000));
        assert_eq!(livret.owners, vec![1, 2]);
        let pea = &g[1];
        assert_eq!((pea.cents, pea.confirmed), (Some(10_500_000), false));
        assert_eq!(
            pea.ceiling_cents, None,
            "PEA ceiling is on deposits, never warned on value"
        );
        assert_eq!(g[2].prev_cents, Some(5_000_000));
        assert_eq!(g[2].cents, None);
        assert_eq!(entry_grid(&d, mi("2025-12"))[2].prev_cents, None);

        d.accounts[0].closed_on = Some("2026-01-20".into());
        let g = entry_grid(&d, mi("2026-02"));
        assert!(
            g.iter().all(|r| r.account_id != 1),
            "closed before the month: hidden"
        );
        assert!(
            entry_grid(&d, mi("2026-01"))
                .iter()
                .any(|r| r.account_id == 1),
            "closed during the month: shown"
        );
    }

    #[test]
    fn valuations_interpolate_then_carry_forward() {
        let mut d = sample();
        d.valuations.push(PropertyValuation {
            property_id: 1,
            month: "2025-11".into(),
            value_cents: 31_000_000,
        });
        let t = valuation_timeline(&d, 1, mi("2026-03"), 5);
        let got: Vec<_> = t
            .iter()
            .map(|p| (p.month.as_str(), p.value_cents, p.origin))
            .collect();
        assert_eq!(
            got,
            [
                ("2026-03", 32_000_000, "reportee"),
                ("2026-02", 32_000_000, "estimee"),
                ("2026-01", 31_666_667, "interpolee"),
                ("2025-12", 31_333_333, "interpolee"),
                ("2025-11", 31_000_000, "estimee"),
            ]
        );
        // From the purchase price (2020-06) to the first valuation, 65 months later; 0 before buying.
        assert_eq!(property_value(&d, 1, mi("2025-10")), 30_984_615);
        assert_eq!(property_value(&d, 1, mi("2020-06")), 30_000_000);
        assert_eq!(property_value(&d, 1, mi("2020-05")), 0);
    }

    #[test]
    fn valuations_grow_after_the_last_one() {
        let mut d = sample();
        d.properties[0].annual_growth_bp = 200;
        assert_eq!(property_value(&d, 1, mi("2027-02")), 32_640_000);
        assert_eq!(
            valuation_timeline(&d, 1, mi("2026-08"), 1)[0].origin,
            "projetee"
        );
        d.properties[0].annual_growth_bp = -1_000;
        assert_eq!(property_value(&d, 1, mi("2028-02")), 25_920_000);
    }

    #[test]
    fn equity_is_projected_until_the_loan_ends() {
        let mut d = sample();
        let e = &property_equity(&d)[0];
        let last = e.points.last().unwrap();
        assert_eq!(
            (last.month.as_str(), last.outstanding_cents),
            ("2040-06", 0)
        );
        assert!(last.projected);
        let now = e.points.iter().find(|p| p.month == "2026-02").unwrap();
        assert!(!now.projected);
        assert!(
            e.points
                .iter()
                .filter(|p| p.projected)
                .all(|p| mi(&p.month) > mi("2026-02"))
        );
        d.loans.clear();
        assert_eq!(
            property_equity(&d)[0].points.last().unwrap().month,
            "2036-02"
        );
    }

    #[test]
    fn allocation_tree_splits_joint_accounts() {
        let d = sample();
        let t = allocation_tree(&d, "Famille", mi("2026-02"));
        assert_eq!(
            t.value_cents,
            financial_assets(&d, mi("2026-02")),
            "splits add back up to the total"
        );
        assert_eq!(t.children.len(), 2);
        assert_eq!(t.children[1].value_cents, 600_000);
        assert_eq!(t.children[0].children.len(), 3);
        assert_eq!(t.children[0].children[0].children[0].value_cents, 600_001);
    }

    #[test]
    fn matrices() {
        let d = sample();
        let mk = member_kind_matrix(&d, mi("2026-02"));
        assert_eq!(
            mk.cols.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
            ["livret_a", "pea", "pea_pme"]
        );
        assert_eq!(mk.cells[1], vec![600_000, 0, 0]);
        assert_eq!(mk.col_totals[0], 1_200_001);
        let dm = monthly_delta_matrix(&d, mi("2026-02"), 2);
        assert_eq!(dm.cols[0].key, "2026-01");
        assert_eq!(dm.cells[0], vec![0, 200_000]);
        assert_eq!(dm.cells[2], vec![5_000_000, 0]);
        let s = dashboard_summary(&d, resolve_month(&d, None));
        assert_eq!(s.month.as_deref(), Some("2026-02"));
        assert_eq!(dashboard_summary(&Data::default(), None).net_worth, None);
    }
}
