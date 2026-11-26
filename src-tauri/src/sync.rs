//! Cloud sync through Cloudflare R2 (S3 API). The cloud object is the single source of truth:
//! each device 3-way merges base (last synced copy) / local / cloud row by row, then uploads with
//! `If-Match` on the cloud ETag, so concurrent writers are serialized and can never diverge.

use crate::db::{self, R, err};
use rusqlite::{Connection, types::Value};
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

const OBJECT: &str = "rustfin.sqlite";
const MAX_BYTES: u64 = 500 * 1024 * 1024;

/// shortcut: secret stored in plain JSON next to the DB (never inside it, the DB is uploaded); move to the OS keyring if shared beyond the family.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Config {
    /// https://<account-id>.r2.cloudflarestorage.com
    pub endpoint: String,
    pub bucket: String,
    pub access_key: String,
    #[serde(default)]
    pub secret_key: String,
}

#[derive(Serialize, Deserialize, Default)]
struct State {
    etag: Option<String>,
}

pub struct Paths {
    pub config: PathBuf,
    dir: PathBuf,
}

impl Paths {
    pub fn new(app_dir: &Path) -> Self {
        Paths {
            config: app_dir.join("sync.json"),
            dir: app_dir.join("sync"),
        }
    }
    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

pub fn load_config(p: &Paths) -> Option<Config> {
    serde_json::from_slice(&std::fs::read(&p.config).ok()?).ok()
}

pub fn save_config(p: &Paths, c: &Config) -> R<()> {
    let same_bucket =
        load_config(p).is_some_and(|o| o.endpoint == c.endpoint && o.bucket == c.bucket);
    std::fs::write(&p.config, serde_json::to_vec_pretty(c).map_err(err)?).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p.config, std::fs::Permissions::from_mode(0o600)).map_err(err)?;
    }
    if !same_bucket {
        let _ = std::fs::remove_dir_all(&p.dir); // new bucket, new history: forget base and ETag
    }
    Ok(())
}

/// Turns sync off; the cloud copy stays where it is.
pub fn disable(p: &Paths) -> R<()> {
    let _ = std::fs::remove_dir_all(&p.dir);
    match std::fs::remove_file(&p.config) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(err(e)),
        _ => Ok(()),
    }
}

// ---------- R2 transport ----------

enum Got {
    Unchanged,
    Missing,
    Body(Vec<u8>, Option<String>),
}

struct Remote {
    bucket: Bucket,
    creds: Credentials,
    agent: ureq::Agent,
}

impl Remote {
    fn new(c: &Config) -> R<Self> {
        let url = c
            .endpoint
            .trim()
            .parse()
            .map_err(|_| "Adresse R2 invalide".to_string())?;
        // R2 calls its region "auto" and aliases "us-east-1" to it; the alias also works with other S3 servers.
        let bucket = Bucket::new(
            url,
            UrlStyle::Path,
            c.bucket.trim().to_string(),
            "us-east-1",
        )
        .map_err(|_| "Adresse R2 invalide".to_string())?;
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        Ok(Remote {
            bucket,
            creds: Credentials::new(c.access_key.trim(), c.secret_key.trim()),
            agent,
        })
    }

    fn get(&self, etag: Option<&str>) -> R<Got> {
        let url = self
            .bucket
            .get_object(Some(&self.creds), OBJECT)
            .sign(Duration::from_secs(300));
        let mut req = self.agent.get(url.as_str());
        if let Some(e) = etag {
            req = req.header("If-None-Match", e);
        }
        let mut resp = req.call().map_err(net)?;
        match resp.status().as_u16() {
            304 => Ok(Got::Unchanged),
            404 => Ok(Got::Missing),
            200 => {
                let etag = header(&resp, "etag");
                let bytes = resp
                    .body_mut()
                    .with_config()
                    .limit(MAX_BYTES)
                    .read_to_vec()
                    .map_err(net)?;
                Ok(Got::Body(bytes, etag))
            }
            _ => Err(status(resp)),
        }
    }

    /// `Ok(None)` = someone uploaded since `etag` (412): download and merge again.
    fn put(&self, bytes: &[u8], etag: Option<&str>) -> R<Option<String>> {
        let url = self
            .bucket
            .put_object(Some(&self.creds), OBJECT)
            .sign(Duration::from_secs(300));
        let req = match etag {
            Some(e) => self.agent.put(url.as_str()).header("If-Match", e),
            None => self.agent.put(url.as_str()).header("If-None-Match", "*"),
        };
        let resp = req.send(bytes).map_err(net)?;
        match resp.status().as_u16() {
            200 => Ok(Some(
                header(&resp, "etag").ok_or("R2 n'a pas renvoyé d'ETag")?,
            )),
            412 => Ok(None),
            _ => Err(status(resp)),
        }
    }
}

fn header<B>(r: &ureq::http::Response<B>, name: &str) -> Option<String> {
    r.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(String::from)
}
fn net(e: impl ToString) -> String {
    format!("Cloud injoignable : {}", e.to_string())
}
/// R2 errors carry an S3 XML body: keep its <Code> (NoSuchBucket, SignatureDoesNotMatch…).
fn status(mut r: ureq::http::Response<ureq::Body>) -> String {
    let s = r.status().as_u16();
    let body = r
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .unwrap_or_default();
    let code = body
        .split_once("<Code>")
        .and_then(|(_, b)| b.split_once("</Code>"))
        .map(|(c, _)| c);
    match (s, code) {
        (_, Some("NoSuchBucket")) => "Cloud : ce bucket n'existe pas".into(),
        (401 | 403, _) => "Cloud : clés d'accès refusées par R2".into(),
        (_, Some(c)) => format!("Cloud : erreur R2 {s} ({c})"),
        _ => format!("Cloud : réponse inattendue de R2 ({s})"),
    }
}

/// Checks the settings by reading the object (absent is fine: first device).
pub fn check(c: &Config) -> R<()> {
    Remote::new(c)?.get(None).map(|_| ())
}

// ---------- sync ----------

#[derive(Serialize, Clone, Default)]
pub struct Outcome {
    /// Rows from another device were merged in: the webview should offer to refresh.
    pub pulled: bool,
}

/// `force` = local rows may have changed (start, after a write); otherwise a cloud 304 ends it.
pub fn sync_once(conn: &Mutex<Connection>, p: &Paths, cfg: &Config, force: bool) -> R<Outcome> {
    std::fs::create_dir_all(&p.dir).map_err(err)?;
    let (state_f, base_f, cloud_f, up_f) = (
        p.file("state.json"),
        p.file("base.sqlite"),
        p.file("cloud.sqlite"),
        p.file("upload.sqlite"),
    );
    let mut st: State = std::fs::read(&state_f)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if !base_f.exists() {
        st.etag = None; // no base to merge against: start from the full cloud copy
    }
    let remote = Remote::new(cfg)?;
    let mut pulled = false;
    for _ in 0..5 {
        let got = remote.get(st.etag.as_deref())?;
        let unchanged = matches!(got, Got::Unchanged);
        let (cloud, cloud_etag) = match got {
            Got::Unchanged => (Some(base_f.clone()), st.etag.clone()),
            Got::Missing => (None, None),
            Got::Body(bytes, etag) => {
                std::fs::write(&cloud_f, bytes).map_err(err)?;
                db::validate_rustfin_db(&cloud_f)?;
                drop(db::open(&cloud_f)?); // migrates a copy made by an older version
                (Some(cloud_f.clone()), etag)
            }
        };
        if unchanged && !force {
            return Ok(Outcome { pulled });
        }
        let push = {
            let mut c = conn.lock().map_err(err)?;
            let push = match &cloud {
                Some(cloud) => {
                    let base = base_f.exists().then_some(base_f.as_path());
                    let m = merge(&mut c, base, cloud)?;
                    pulled |= m.pulled;
                    m.push
                }
                None => true,
            };
            if push {
                db::export_db(&c, &up_f)?;
            }
            push
        };
        if !push {
            if let Some(cloud) = &cloud
                && cloud != &base_f
            {
                std::fs::rename(cloud, &base_f).map_err(err)?;
            }
            st.etag = cloud_etag;
            return save_state(&state_f, &st).map(|_| Outcome { pulled });
        }
        let bytes = std::fs::read(&up_f).map_err(err)?;
        if let Some(etag) = remote.put(&bytes, cloud_etag.as_deref())? {
            std::fs::rename(&up_f, &base_f).map_err(err)?;
            st.etag = Some(etag);
            return save_state(&state_f, &st).map(|_| Outcome { pulled });
        }
        st.etag = None; // lost the race: fetch the newer cloud copy (base stays the old one, still correct)
    }
    Err("Cloud très sollicité : nouvel essai plus tard".into())
}

fn save_state(f: &Path, st: &State) -> R<()> {
    std::fs::write(f, serde_json::to_vec(st).map_err(err)?).map_err(err)
}

// ---------- 3-way merge ----------

struct Merged {
    pulled: bool,
    push: bool,
}

type Rows = BTreeMap<String, Vec<Value>>;

struct Table {
    name: String,
    cols: Vec<String>,
    pk: Vec<usize>,
}

fn tables(c: &Connection) -> R<Vec<Table>> {
    let names: Vec<String> = c
        .prepare("SELECT name FROM main.sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .map_err(err)?;
    names
        .into_iter()
        .map(|name| {
            let info: Vec<(String, i64)> = c
                .prepare(&format!(
                    "SELECT name, pk FROM pragma_table_info('{name}') ORDER BY cid"
                ))
                .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
                .map_err(err)?;
            let mut pk: Vec<(i64, usize)> = info
                .iter()
                .enumerate()
                .filter(|(_, (_, k))| *k > 0)
                .map(|(i, (_, k))| (*k, i))
                .collect();
            pk.sort();
            let cols = info.into_iter().map(|(n, _)| n).collect();
            Ok(Table {
                name,
                cols,
                pk: pk.into_iter().map(|(_, i)| i).collect(),
            })
        })
        .collect()
}

fn rows(c: &Connection, schema: &str, t: &Table) -> R<Rows> {
    let cols = t
        .cols
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(",");
    let mut s = c
        .prepare(&format!("SELECT {cols} FROM {schema}.\"{}\"", t.name))
        .map_err(err)?;
    let mut out = Rows::new();
    let mut q = s.query([]).map_err(err)?;
    while let Some(r) = q.next().map_err(err)? {
        let row: Vec<Value> = (0..t.cols.len())
            .map(|i| r.get(i))
            .collect::<Result<_, _>>()
            .map_err(err)?;
        let key = format!("{:?}", t.pk.iter().map(|&i| &row[i]).collect::<Vec<_>>());
        out.insert(key, row);
    }
    Ok(out)
}

/// One row: unchanged side takes the other; both changed → column by column, local wins on the
/// same column; deleted on one side and changed on the other → deleted (like ON DELETE CASCADE).
fn merge_row<'a>(
    b: Option<&'a Vec<Value>>,
    l: Option<&'a Vec<Value>>,
    r: Option<&'a Vec<Value>>,
) -> Option<Vec<Value>> {
    if l == r || r == b {
        return l.cloned();
    }
    if l == b {
        return r.cloned();
    }
    match (b, l, r) {
        (Some(b), Some(l), Some(r)) => Some(
            (0..l.len())
                .map(|i| {
                    if l[i] == b[i] {
                        r[i].clone()
                    } else {
                        l[i].clone()
                    }
                })
                .collect(),
        ),
        (None, Some(l), Some(_)) => Some(l.clone()), // both inserted the same key: local wins
        _ => None,
    }
}

/// Merges `cloud` into the live connection, `base` being the copy both sides started from.
fn merge(c: &mut Connection, base: Option<&Path>, cloud: &Path) -> R<Merged> {
    c.execute("ATTACH ?1 AS cloud", [cloud.to_string_lossy()])
        .map_err(err)?;
    if let Some(b) = base {
        c.execute("ATTACH ?1 AS base", [b.to_string_lossy()])
            .map_err(err)?;
    }
    // FKs off: replacing a parent must not cascade-delete children we are about to merge.
    c.pragma_update(None, "foreign_keys", false).map_err(err)?;
    let res = merge_attached(c, base.is_some());
    let _ = c.pragma_update(None, "foreign_keys", true);
    let _ = c.execute_batch("DETACH cloud");
    if base.is_some() {
        let _ = c.execute_batch("DETACH base");
    }
    res
}

fn merge_attached(c: &mut Connection, has_base: bool) -> R<Merged> {
    let tx = c.transaction().map_err(err)?;
    let mut m = Merged {
        pulled: false,
        push: false,
    };
    for t in tables(&tx)? {
        let local = rows(&tx, "main", &t)?;
        let cloud = rows(&tx, "cloud", &t)?;
        let base = if has_base {
            rows(&tx, "base", &t)?
        } else {
            Rows::new()
        };
        let keys: BTreeSet<&String> = local
            .keys()
            .chain(cloud.keys())
            .chain(base.keys())
            .collect();
        let cols = t
            .cols
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(",");
        let marks = vec!["?"; t.cols.len()].join(",");
        let pk_where =
            t.pk.iter()
                .map(|&i| format!("\"{}\" IS ?", t.cols[i]))
                .collect::<Vec<_>>()
                .join(" AND ");
        for k in keys {
            let (l, r) = (local.get(k), cloud.get(k));
            let out = merge_row(base.get(k), l, r);
            m.push |= out.as_ref() != r;
            if out.as_ref() == l {
                continue;
            }
            m.pulled = true;
            if let Some(l) = l {
                let pk: Vec<&Value> = t.pk.iter().map(|&i| &l[i]).collect();
                tx.execute(
                    &format!("DELETE FROM main.\"{}\" WHERE {pk_where}", t.name),
                    rusqlite::params_from_iter(pk),
                )
                .map_err(err)?;
            }
            if let Some(o) = out {
                tx.execute(
                    &format!("INSERT INTO main.\"{}\" ({cols}) VALUES ({marks})", t.name),
                    rusqlite::params_from_iter(o),
                )
                .map_err(err)?;
            }
        }
    }
    // Children whose parent was deleted on the other device go too.
    // shortcut: also drops a loan whose property vanished instead of SET NULL; rare, revisit if it bites.
    let orphans: Vec<(String, i64)> = tx
        .prepare("SELECT \"table\", rowid FROM pragma_foreign_key_check WHERE rowid IS NOT NULL")
        .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)?;
    for (t, rowid) in orphans {
        tx.execute(&format!("DELETE FROM main.\"{t}\" WHERE rowid=?1"), [rowid])
            .map_err(err)?;
        m.push = true;
    }
    tx.commit().map_err(err)?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Account, Snapshot};

    /// Three files in a temp dir: base, local (live) and cloud, all starting from the same data.
    fn setup(name: &str) -> (PathBuf, Connection, i64, i64) {
        let dir = std::env::temp_dir().join(format!("rustfin-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = db::open(&dir.join("local.sqlite")).unwrap();
        let acc = db::save_account(
            &mut c,
            &Account {
                id: None,
                kind: "livret_a".into(),
                label: "Livret".into(),
                institution: "Banque".into(),
                opened_on: "2020-01-01".into(),
                closed_on: None,
                owners: vec![],
            },
        )
        .unwrap();
        let h: i64 = c
            .query_row("SELECT id FROM holding", [], |r| r.get(0))
            .unwrap();
        db::save_snapshot(
            &c,
            &Snapshot {
                holding_id: h,
                month: "2024-01".into(),
                balance_cents: 100,
                units_milli: None,
                confirmed: true,
            },
        )
        .unwrap();
        db::export_db(&c, &dir.join("base.sqlite")).unwrap();
        db::export_db(&c, &dir.join("cloud.sqlite")).unwrap();
        (dir, c, acc, h)
    }

    fn get<T: rusqlite::types::FromSql>(c: &Connection, sql: &str) -> T {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn edits_on_different_columns_both_kept_same_column_local_wins() {
        let (dir, mut c, acc, h) = setup("cols");
        let cloud = db::open(&dir.join("cloud.sqlite")).unwrap();
        cloud
            .execute(
                "UPDATE account SET institution='Cloud', label='CloudLabel' WHERE id=?1",
                [acc],
            )
            .unwrap();
        cloud
            .execute(
                "UPDATE snapshot SET balance_cents=300 WHERE holding_id=?1",
                [h],
            )
            .unwrap();
        drop(cloud);
        c.execute("UPDATE account SET label='Local' WHERE id=?1", [acc])
            .unwrap();
        let m = merge(
            &mut c,
            Some(&dir.join("base.sqlite")),
            &dir.join("cloud.sqlite"),
        )
        .unwrap();
        assert!(m.pulled && m.push);
        assert_eq!(get::<String>(&c, "SELECT label FROM account"), "Local");
        assert_eq!(
            get::<String>(&c, "SELECT institution FROM account"),
            "Cloud"
        );
        assert_eq!(get::<i64>(&c, "SELECT balance_cents FROM snapshot"), 300);
    }

    #[test]
    fn remote_delete_beats_local_update_and_cascades() {
        let (dir, mut c, acc, h) = setup("del");
        let cloud = db::open(&dir.join("cloud.sqlite")).unwrap();
        cloud
            .execute("DELETE FROM account WHERE id=?1", [acc])
            .unwrap(); // cascades holding + snapshot
        drop(cloud);
        c.execute("UPDATE account SET label='Local' WHERE id=?1", [acc])
            .unwrap();
        c.execute(
            "INSERT INTO snapshot (holding_id, month, balance_cents) VALUES (?1, '2024-02', 5)",
            [h],
        )
        .unwrap();
        merge(
            &mut c,
            Some(&dir.join("base.sqlite")),
            &dir.join("cloud.sqlite"),
        )
        .unwrap();
        assert_eq!(get::<i64>(&c, "SELECT count(*) FROM account"), 0);
        assert_eq!(get::<i64>(&c, "SELECT count(*) FROM holding"), 0);
        assert_eq!(
            get::<i64>(&c, "SELECT count(*) FROM snapshot"),
            0,
            "orphan snapshot dropped"
        );
    }

    #[test]
    fn concurrent_inserts_are_both_kept_and_nothing_to_push_when_equal() {
        let (dir, mut c, _, _) = setup("ins");
        let mut cloud = db::open(&dir.join("cloud.sqlite")).unwrap();
        let mk = |c: &mut Connection, label: &str| {
            db::save_account(
                c,
                &Account {
                    id: None,
                    kind: "livret_a".into(),
                    label: label.into(),
                    institution: String::new(),
                    opened_on: "2021-01-01".into(),
                    closed_on: None,
                    owners: vec![],
                },
            )
            .unwrap()
        };
        let a = mk(&mut cloud, "Cloud");
        drop(cloud);
        let b = mk(&mut c, "Local");
        assert_ne!(a, b);
        let m = merge(
            &mut c,
            Some(&dir.join("base.sqlite")),
            &dir.join("cloud.sqlite"),
        )
        .unwrap();
        assert!(m.pulled && m.push);
        assert_eq!(get::<i64>(&c, "SELECT count(*) FROM account"), 3);
        assert_eq!(get::<i64>(&c, "SELECT count(*) FROM holding"), 3);
        // Once both sides hold the same rows, a merge changes nothing.
        db::export_db(&c, &dir.join("same.sqlite")).unwrap();
        let m = merge(
            &mut c,
            Some(&dir.join("base.sqlite")),
            &dir.join("same.sqlite"),
        )
        .unwrap();
        assert!(!m.pulled && !m.push);
    }

    /// Two devices through a real bucket. Point it at a SCRATCH bucket, it overwrites `rustfin.sqlite`:
    /// SYNC_TEST_ENDPOINT=… SYNC_TEST_BUCKET=… SYNC_TEST_KEY=… SYNC_TEST_SECRET=… cargo test two_devices -- --ignored
    #[test]
    #[ignore]
    fn two_devices_through_the_bucket() {
        let env = |k: &str| std::env::var(k).expect(k);
        let cfg = Config {
            endpoint: env("SYNC_TEST_ENDPOINT"),
            bucket: env("SYNC_TEST_BUCKET"),
            access_key: env("SYNC_TEST_KEY"),
            secret_key: env("SYNC_TEST_SECRET"),
        };
        let (dir, a, acc, _) = setup("e2e");
        let a = Mutex::new(a);
        let pa = Paths::new(&dir.join("a"));
        let pb = Paths::new(&dir.join("b"));
        let b = Mutex::new(db::open(&dir.join("b.sqlite")).unwrap());
        // Start from an empty bucket: delete what a previous run left.
        let r = Remote::new(&cfg).unwrap();
        let del = r
            .bucket
            .delete_object(Some(&r.creds), OBJECT)
            .sign(Duration::from_secs(60));
        r.agent.delete(del.as_str()).call().unwrap();

        sync_once(&a, &pa, &cfg, true).unwrap(); // first upload
        assert!(sync_once(&b, &pb, &cfg, true).unwrap().pulled);
        assert!(
            !sync_once(&a, &pa, &cfg, false).unwrap().pulled,
            "304: nothing new"
        );

        a.lock()
            .unwrap()
            .execute("UPDATE account SET label='A' WHERE id=?1", [acc])
            .unwrap();
        b.lock()
            .unwrap()
            .execute("UPDATE account SET institution='B' WHERE id=?1", [acc])
            .unwrap();
        sync_once(&a, &pa, &cfg, true).unwrap();
        assert!(sync_once(&b, &pb, &cfg, true).unwrap().pulled);
        assert!(sync_once(&a, &pa, &cfg, true).unwrap().pulled);
        for c in [&a, &b] {
            let c = c.lock().unwrap();
            assert_eq!(
                get::<String>(&c, "SELECT label || '/' || institution FROM account"),
                "A/B"
            );
        }

        // Stale ETag: B uploads behind A's back, A's PUT gets 412 and A merges again.
        b.lock()
            .unwrap()
            .execute("UPDATE account SET opened_on='2019-01-01'", [])
            .unwrap();
        sync_once(&b, &pb, &cfg, true).unwrap();
        let st: State =
            serde_json::from_slice(&std::fs::read(pa.file("state.json")).unwrap()).unwrap();
        let bytes = std::fs::read(pa.file("base.sqlite")).unwrap();
        assert_eq!(
            r.put(&bytes, st.etag.as_deref()).unwrap(),
            None,
            "stale If-Match must be refused"
        );
        a.lock()
            .unwrap()
            .execute("UPDATE account SET closed_on='2025-01-01'", [])
            .unwrap();
        sync_once(&a, &pa, &cfg, true).unwrap();
        sync_once(&b, &pb, &cfg, true).unwrap();
        for c in [&a, &b] {
            let c = c.lock().unwrap();
            assert_eq!(
                get::<String>(&c, "SELECT opened_on || '/' || closed_on FROM account"),
                "2019-01-01/2025-01-01"
            );
        }
    }

    #[test]
    fn first_sync_without_base_takes_cloud_rows() {
        let (dir, _, _, _) = setup("nobase");
        let mut fresh = db::open(&dir.join("fresh.sqlite")).unwrap();
        let m = merge(&mut fresh, None, &dir.join("cloud.sqlite")).unwrap();
        assert!(m.pulled && !m.push);
        assert_eq!(get::<i64>(&fresh, "SELECT count(*) FROM snapshot"), 1);
    }
}
