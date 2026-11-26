mod calc;
mod cpi;
mod dash;
mod db;
mod demo;
mod presets;
mod sync;

use db::{
    Account, Data, Deposit, Family, Holding, Loan, Member, Note, Property, PropertyValuation, R,
    Snapshot, Table, err,
};
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

struct Db {
    conn: Mutex<Connection>,
    path: PathBuf,
    sync: sync::Paths,
    /// Wakes the sync thread after a write.
    dirty: Sender<()>,
}

impl Db {
    fn with<T>(&self, f: impl FnOnce(&mut Connection) -> R<T>) -> R<T> {
        let mut c = self.conn.lock().map_err(err)?;
        let before = c.total_changes();
        let out = f(&mut c);
        if c.total_changes() != before {
            let _ = self.dirty.send(());
        }
        out
    }
    fn data(&self) -> R<Data> {
        self.with(|c| db::load_data(c))
    }
}

/// Months coming from the webview are validated before use.
fn month(d: &Data, m: Option<String>) -> R<Option<i32>> {
    if let Some(m) = &m {
        db::check_month(m)?;
    }
    Ok(calc::resolve_month(d, m.as_deref()))
}

// ---------- presets ----------

#[tauri::command]
fn list_presets() -> Vec<presets::Preset> {
    presets::all_presets()
}

// ---------- CRUD ----------

#[tauri::command]
fn get_family(db: State<Db>) -> R<Option<Family>> {
    db.with(|c| db::get_family(c))
}
#[tauri::command]
fn save_family(db: State<Db>, family: Family) -> R<i64> {
    db.with(|c| db::save_family(c, &family))
}
#[tauri::command]
fn list_members(db: State<Db>) -> R<Vec<Member>> {
    db.with(|c| db::list_members(c))
}
#[tauri::command]
fn save_member(db: State<Db>, member: Member) -> R<i64> {
    db.with(|c| db::save_member(c, &member))
}
#[tauri::command]
fn list_accounts(db: State<Db>) -> R<Vec<Account>> {
    db.with(|c| db::list_accounts(c))
}
#[tauri::command]
fn save_account(db: State<Db>, account: Account) -> R<i64> {
    db.with(|c| db::save_account(c, &account))
}
#[tauri::command]
fn reorder_accounts(db: State<Db>, ids: Vec<i64>) -> R<()> {
    db.with(|c| db::reorder_accounts(c, &ids))
}
#[tauri::command]
fn list_holdings(db: State<Db>) -> R<Vec<Holding>> {
    db.with(|c| db::list_holdings(c))
}
#[tauri::command]
fn save_holding(db: State<Db>, holding: Holding) -> R<i64> {
    db.with(|c| db::save_holding(c, &holding))
}
#[tauri::command]
fn list_snapshots(db: State<Db>) -> R<Vec<Snapshot>> {
    db.with(|c| db::list_snapshots(c))
}
#[tauri::command]
fn save_snapshot(db: State<Db>, snapshot: Snapshot) -> R<()> {
    db.with(|c| db::save_snapshot(c, &snapshot))
}
#[tauri::command]
fn delete_snapshot(db: State<Db>, holding_id: i64, month: String) -> R<()> {
    db.with(|c| db::delete_snapshot(c, holding_id, &month))
}
#[tauri::command]
fn save_deposit(db: State<Db>, deposit: Deposit) -> R<()> {
    db.with(|c| db::save_deposit(c, &deposit))
}
#[tauri::command]
fn delete_deposit(db: State<Db>, account_id: i64, month: String) -> R<()> {
    db.with(|c| db::delete_deposit(c, account_id, &month))
}
#[tauri::command]
fn list_notes(db: State<Db>) -> R<Vec<Note>> {
    db.with(|c| db::list_notes(c))
}
#[tauri::command]
fn save_note(db: State<Db>, month: String, text: String) -> R<()> {
    db.with(|c| db::save_note(c, &month, &text))
}
/// Rows of the « Saisie du mois » grid for `month`.
#[tauri::command]
fn entry_grid(db: State<Db>, month: String) -> R<Vec<calc::EntryRow>> {
    db::check_month(&month)?;
    Ok(calc::entry_grid(&db.data()?, calc::mi(&month)))
}
/// « Reprendre le mois précédent »; returns how many balances were copied.
#[tauri::command]
fn copy_previous_month(db: State<Db>, month: String) -> R<usize> {
    db.with(|c| db::copy_previous_month(c, &month))
}
#[tauri::command]
fn list_properties(db: State<Db>) -> R<Vec<Property>> {
    db.with(|c| db::list_properties(c))
}
#[tauri::command]
fn save_property(db: State<Db>, property: Property) -> R<i64> {
    db.with(|c| db::save_property(c, &property))
}
#[tauri::command]
fn list_valuations(db: State<Db>) -> R<Vec<PropertyValuation>> {
    db.with(|c| db::list_valuations(c))
}
#[tauri::command]
fn save_valuation(db: State<Db>, valuation: PropertyValuation) -> R<()> {
    db.with(|c| db::save_valuation(c, &valuation))
}
#[tauri::command]
fn delete_valuation(db: State<Db>, property_id: i64, month: String) -> R<()> {
    db.with(|c| db::delete_valuation(c, property_id, &month))
}
#[tauri::command]
fn list_loans(db: State<Db>) -> R<Vec<Loan>> {
    db.with(|c| db::list_loans(c))
}
#[tauri::command]
fn save_loan(db: State<Db>, loan: Loan) -> R<i64> {
    db.with(|c| db::save_loan(c, &loan))
}
/// Deletes a family, member, account, holding, property or loan by id.
#[tauri::command]
fn delete_row(db: State<Db>, table: Table, id: i64) -> R<()> {
    db.with(|c| db::delete(c, table, id))
}

/// Monthly instalment (cents, without insurance) of a loan being typed, before it is saved.
#[tauri::command]
fn loan_payment(loan: Loan) -> R<i64> {
    db::check_loan(&loan)?;
    Ok(calc::amortization_schedule(&loan).payment_cents)
}

// ---------- demo data ----------

#[tauri::command]
fn load_demo(db: State<Db>, end_month: String) -> R<()> {
    db.with(|c| demo::load(c, &end_month))
}
#[tauri::command]
fn remove_demo(db: State<Db>) -> R<()> {
    db.with(demo::remove)
}

// ---------- ready-to-draw reads ----------

#[tauri::command]
fn dashboard_summary(db: State<Db>, month: Option<String>) -> R<calc::Summary> {
    let d = db.data()?;
    Ok(calc::dashboard_summary(&d, self::month(&d, month)?))
}
#[tauri::command]
fn net_worth_series(db: State<Db>) -> R<Vec<calc::NetWorthPoint>> {
    Ok(calc::net_worth_by_month(&db.data()?))
}
#[tauri::command]
fn variations(db: State<Db>, month: Option<String>) -> R<Vec<calc::Variation>> {
    let d = db.data()?;
    Ok(self::month(&d, month)?.map_or(vec![], |m| calc::variations(&d, m)))
}
#[tauri::command]
fn allocation_tree(db: State<Db>, month: Option<String>) -> R<Option<calc::Node>> {
    let d = db.data()?;
    let name = db
        .with(|c| db::get_family(c))?
        .map_or("Famille".into(), |f| f.name);
    Ok(self::month(&d, month)?.map(|m| calc::allocation_tree(&d, &name, m)))
}
#[tauri::command]
fn member_kind_matrix(db: State<Db>, month: Option<String>) -> R<Option<calc::Matrix>> {
    let d = db.data()?;
    Ok(self::month(&d, month)?.map(|m| calc::member_kind_matrix(&d, m)))
}
/// `months`: how many columns (default 12).
#[tauri::command]
fn monthly_delta_matrix(
    db: State<Db>,
    month: Option<String>,
    months: Option<i32>,
) -> R<Option<calc::Matrix>> {
    let d = db.data()?;
    Ok(self::month(&d, month)?
        .map(|m| calc::monthly_delta_matrix(&d, m, months.unwrap_or(12).clamp(1, 600))))
}
/// Every chart of « Tableau de bord ». `member`: one member's view, else the family; `months`: window, else all;
/// `real`: amounts in euros of the latest month (inflation removed).
#[tauri::command]
fn dashboard(
    db: State<Db>,
    member: Option<i64>,
    months: Option<i32>,
    real: Option<bool>,
) -> R<dash::Dashboard> {
    let d = db.data()?;
    if let Some(m) = member
        && !d.members.iter().any(|p| p.id == Some(m))
    {
        return Err(format!("Membre {m} introuvable"));
    }
    let name = db
        .with(|c| db::get_family(c))?
        .map_or("Famille".into(), |f| f.name);
    let cpi = match real {
        Some(true) => Some(db.with(|c| cpi::table(c))?),
        _ => None,
    };
    Ok(dash::dashboard(
        &d,
        &name,
        member,
        months.map(|n| n.clamp(1, 600)),
        cpi.as_ref(),
    ))
}

// ---------- inflation ----------

/// Last month with a known price index.
#[tauri::command]
fn cpi_last_month(db: State<Db>) -> R<Option<String>> {
    Ok(cpi::last(&db.with(|c| cpi::table(c))?))
}
/// Pulls the price index from INSEE (network); returns the last known month afterwards.
#[tauri::command(async)]
fn update_cpi(db: State<'_, Db>) -> R<Option<String>> {
    let rows = cpi::fetch()?; // outside the lock: the app keeps working while INSEE answers
    db.with(|c| cpi::store(c, &rows))?;
    cpi_last_month(db)
}
#[tauri::command]
fn property_equity_series(db: State<Db>) -> R<Vec<calc::PropertyEquity>> {
    Ok(calc::property_equity(&db.data()?))
}
#[tauri::command]
fn amortization_schedule(db: State<Db>, loan_id: i64) -> R<calc::Schedule> {
    let loans = db.with(|c| db::list_loans(c))?;
    let l = loans
        .iter()
        .find(|l| l.id == Some(loan_id))
        .ok_or(format!("Prêt {loan_id} introuvable"))?;
    Ok(calc::amortization_schedule(l))
}
/// Value of a property for the `months` months up to `month`, newest first, carried forward.
#[tauri::command]
fn valuation_timeline(
    db: State<Db>,
    property_id: i64,
    month: String,
    months: Option<i32>,
) -> R<Vec<calc::ValuationPoint>> {
    db::check_month(&month)?;
    Ok(calc::valuation_timeline(
        &db.data()?,
        property_id,
        calc::mi(&month),
        months.unwrap_or(12).clamp(1, 600),
    ))
}
#[tauri::command]
fn ceiling_fill(db: State<Db>, month: Option<String>) -> R<Vec<calc::CeilingFill>> {
    let d = db.data()?;
    Ok(self::month(&d, month)?.map_or(vec![], |m| calc::ceiling_fill(&d, m)))
}

// ---------- cloud sync (Cloudflare R2) ----------

#[derive(serde::Serialize, Clone)]
struct SyncEvent {
    ok: bool,
    pulled: bool,
    error: Option<String>,
}

/// Runs for the whole session: on start, right after writes (3 s settle), and every 30 s.
fn sync_loop(app: AppHandle, rx: Receiver<()>) {
    let mut force = true;
    loop {
        let db = app.state::<Db>();
        if let Some(cfg) = sync::load_config(&db.sync) {
            let ev = match sync::sync_once(&db.conn, &db.sync, &cfg, force) {
                Ok(o) => SyncEvent {
                    ok: true,
                    pulled: o.pulled,
                    error: None,
                },
                Err(e) => SyncEvent {
                    ok: false,
                    pulled: false,
                    error: Some(e),
                },
            };
            let _ = app.emit("sync", ev);
        }
        force = rx.recv_timeout(Duration::from_secs(30)).is_ok();
        if force {
            std::thread::sleep(Duration::from_secs(3));
            while rx.try_recv().is_ok() {}
        }
    }
}

/// Settings without the secret, or None when sync is off.
#[tauri::command]
fn sync_config_get(db: State<Db>) -> Option<sync::Config> {
    sync::load_config(&db.sync).map(|c| sync::Config {
        secret_key: String::new(),
        ..c
    })
}
/// Checks the keys against R2, then saves and syncs. An empty secret keeps the saved one.
#[tauri::command]
fn sync_config_save(db: State<'_, Db>, mut config: sync::Config) -> R<()> {
    if config.secret_key.trim().is_empty() {
        config.secret_key = sync::load_config(&db.sync)
            .map(|c| c.secret_key)
            .unwrap_or_default();
    }
    sync::check(&config)?;
    sync::save_config(&db.sync, &config)?;
    db.dirty.send(()).map_err(err)
}
#[tauri::command]
fn sync_disable(db: State<Db>) -> R<()> {
    sync::disable(&db.sync)
}
#[tauri::command]
fn sync_now(db: State<Db>) -> R<()> {
    db.dirty.send(()).map_err(err)
}

// ---------- backup ----------

/// Where the data file lives, shown in Paramètres.
#[tauri::command]
fn data_path(db: State<Db>) -> String {
    db.path.display().to_string()
}
#[tauri::command]
fn export_db(db: State<Db>, path: String) -> R<()> {
    db.with(|c| db::export_db(c, &PathBuf::from(path)))
}
#[tauri::command]
fn import_db(db: State<Db>, path: String) -> R<()> {
    db.with(|c| db::import_db(c, &db.path, &PathBuf::from(path)))
}
#[tauri::command]
fn export_csv(db: State<Db>, path: String) -> R<()> {
    db.with(|c| db::export_csv(c, &PathBuf::from(path)))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("rustfin.sqlite");
            if let Err(e) = db::backup_on_start(&path, &dir.join("backups"), 10) {
                eprintln!("RustFin: sauvegarde au démarrage impossible : {e}"); // never block the start
            }
            let conn = db::open(&path)?;
            let (dirty, rx) = std::sync::mpsc::channel();
            app.manage(Db {
                conn: Mutex::new(conn),
                path,
                sync: sync::Paths::new(&dir),
                dirty,
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || sync_loop(handle, rx));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_presets,
            get_family,
            save_family,
            list_members,
            save_member,
            list_accounts,
            save_account,
            reorder_accounts,
            list_holdings,
            save_holding,
            list_snapshots,
            save_snapshot,
            delete_snapshot,
            save_deposit,
            delete_deposit,
            list_notes,
            save_note,
            entry_grid,
            copy_previous_month,
            valuation_timeline,
            list_properties,
            save_property,
            list_valuations,
            save_valuation,
            delete_valuation,
            list_loans,
            save_loan,
            loan_payment,
            load_demo,
            remove_demo,
            delete_row,
            dashboard_summary,
            dashboard,
            net_worth_series,
            variations,
            allocation_tree,
            member_kind_matrix,
            monthly_delta_matrix,
            property_equity_series,
            amortization_schedule,
            ceiling_fill,
            cpi_last_month,
            update_cpi,
            data_path,
            export_db,
            import_db,
            export_csv,
            sync_config_get,
            sync_config_save,
            sync_disable,
            sync_now,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
