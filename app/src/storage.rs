//! 持久化：SQLite（默认）与 PostgreSQL 双后端，同一套实体表。
//! 实体落关系表（id/site_slug/slug/status 索引列 + data JSON/JSONB），
//! 杂项状态（组织/KV/会话/AI 配置等）落 cms_state。
//! 配置：CMS_DATABASE_URL=sqlite://path/to.db | postgres://user:pass@host/db
//! 兼容：CMS_DATA=xxx.json 时走旧 JSON 文件（测试/迁移）。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value as Json};

/// (db key, 表名)
const ENTITY_TABLES: &[(&str, &str)] = &[
    ("sites", "sites"),
    ("postTypes", "post_types"),
    ("components", "components"),
    ("entries", "entries"),
    ("media", "media"),
    ("users", "users"),
    ("apiKeys", "api_keys"),
    ("redirects", "redirects"),
    ("webhooks", "webhooks"),
    ("auditLogs", "audit_logs"),
    ("analyticsEvents", "analytics_events"),
];

const MISC_KEYS: &[&str] = &[
    "organization", "kv", "settings", "generatedPages", "sessions",
    "invitations", "operations", "schemaVersions", "nextId", "aiSettings", "generatedPlugins", "jobs", "changeSets", "ragIndex", "collab", "mcpServers", "forms", "formSubmissions",
];

pub enum Storage {
    Sqlite {
        path: PathBuf,
        conn: Mutex<Option<rusqlite::Connection>>,
    },
    Postgres {
        url: String,
        client: Arc<Mutex<Option<postgres::Client>>>,
    },
    JsonFile(PathBuf),
}

impl Storage {
    pub fn from_env(workspace_root: &std::path::Path) -> Self {
        if let Ok(url) = std::env::var("CMS_DATABASE_URL") {
            if let Some(path) = url.strip_prefix("sqlite://") {
                return Storage::Sqlite {
                    path: PathBuf::from(path),
                    conn: Mutex::new(None),
                };
            }
            if url.starts_with("postgres://") || url.starts_with("postgresql://") {
                return Storage::Postgres { url, client: Arc::new(Mutex::new(None)) };
            }
            eprintln!("[cms] 未识别的 CMS_DATABASE_URL，回退 SQLite 默认路径");
        }
        if let Ok(data) = std::env::var("CMS_DATA") {
            if data.ends_with(".json") {
                return Storage::JsonFile(PathBuf::from(data));
            }
            if data.ends_with(".db") || data.ends_with(".sqlite") {
                return Storage::Sqlite { path: PathBuf::from(data), conn: Mutex::new(None) };
            }
        }
        Storage::Sqlite {
            path: workspace_root.join("app/storage/cms.db"),
            conn: Mutex::new(None),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Storage::Sqlite { path, .. } => format!("sqlite:{}", path.display()),
            Storage::Postgres { url, .. } => {
                // 隐去密码
                let masked = match (url.find("://"), url.find('@')) {
                    (Some(a), Some(b)) if b > a => format!("{}://***@{}", &url[..a], &url[b + 1..]),
                    _ => url.clone(),
                };
                format!("postgres:{masked}")
            }
            Storage::JsonFile(p) => format!("json:{}", p.display()),
        }
    }

    fn ddl(postgres: bool) -> Vec<String> {
        let (int, data_ty) = if postgres { ("BIGINT", "JSONB") } else { ("INTEGER", "TEXT") };
        let mut out = vec![format!(
            "CREATE TABLE IF NOT EXISTS cms_state (id {int} PRIMARY KEY, data {data_ty} NOT NULL, updated_at {int})"
        )];
        for (_, table) in ENTITY_TABLES {
            out.push(format!(
                "CREATE TABLE IF NOT EXISTS {table} (id {int} PRIMARY KEY, site_slug TEXT, slug TEXT, status TEXT, hash TEXT, data {data_ty} NOT NULL)"
            ));
            out.push(format!(
                "CREATE INDEX IF NOT EXISTS idx_{table}_site ON {table} (site_slug)"
            ));
            // 旧库补 hash 列（增量写入用）；已存在时报错忽略
            out.push(format!("ALTER TABLE {table} ADD COLUMN hash TEXT"));
        }
        out.push("CREATE INDEX IF NOT EXISTS idx_entries_type_status ON entries (slug, status)".into());
        out
    }

    fn assemble(misc: Json, mut tables: std::collections::HashMap<String, Vec<Json>>) -> Option<Json> {
        if misc.is_null() && tables.values().all(|v| v.is_empty()) {
            return None;
        }
        let mut db = if misc.is_object() { misc } else { json!({}) };
        for (key, table) in ENTITY_TABLES {
            db[key] = json!(tables.remove(*table).unwrap_or_default());
        }
        Some(db)
    }

    fn split(db: &Json) -> (Json, Vec<(&'static str, Vec<Json>)>) {
        let mut misc = json!({});
        for k in MISC_KEYS {
            if !db[k].is_null() {
                misc[k] = db[k].clone();
            }
        }
        let tables = ENTITY_TABLES
            .iter()
            .map(|(key, table)| {
                (*table, db[key].as_array().cloned().unwrap_or_default())
            })
            .collect();
        (misc, tables)
    }

    fn row_hash(item: &Json) -> String {
        crate::full::sha256_hex(&item.to_string())
    }

    fn row_cols(item: &Json) -> (i64, Option<String>, Option<String>, Option<String>) {
        (
            item["id"].as_i64().unwrap_or(0),
            item["siteSlug"].as_str().map(|s| s.to_string()),
            item["slug"].as_str()
                .or_else(|| item["postType"].as_str())
                .or_else(|| item["email"].as_str())
                .map(|s| s.to_string()),
            item["status"].as_str().map(|s| s.to_string()),
        )
    }

    pub fn load(&self, workspace_root: &std::path::Path) -> Option<Json> {
        let loaded = match self {
            Storage::JsonFile(p) => std::fs::read_to_string(p)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            Storage::Sqlite { path, conn } => self.load_sqlite(path, conn),
            Storage::Postgres { url, client } => self.load_postgres(url, client),
        };
        if loaded.is_some() {
            return loaded;
        }
        // 旧 JSON 文件迁移（首次切到数据库时）
        let legacy = workspace_root.join("app/storage/cms.json");
        if let Ok(s) = std::fs::read_to_string(&legacy) {
            if let Ok(v) = serde_json::from_str::<Json>(&s) {
                eprintln!("[cms] 从旧 cms.json 迁移到数据库");
                return Some(v);
            }
        }
        None
    }

    fn sqlite_conn<'a>(
        path: &PathBuf,
        conn: &'a Mutex<Option<rusqlite::Connection>>,
    ) -> std::sync::MutexGuard<'a, Option<rusqlite::Connection>> {
        let mut guard = conn.lock().unwrap();
        if guard.is_none() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let c = rusqlite::Connection::open(path)
                .unwrap_or_else(|e| panic!("[cms] 打开 SQLite {} 失败: {e}", path.display()));
            let _ = c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;");
            for stmt in Self::ddl(false) {
                let _ = c.execute_batch(&stmt);
            }
            *guard = Some(c);
        }
        guard
    }

    fn load_sqlite(
        &self,
        path: &PathBuf,
        conn: &Mutex<Option<rusqlite::Connection>>,
    ) -> Option<Json> {
        let guard = Self::sqlite_conn(path, conn);
        let c = guard.as_ref().unwrap();
        let misc: Option<String> = c
            .query_row("SELECT data FROM cms_state WHERE id=1", [], |r| r.get(0))
            .ok();
        let mut tables = std::collections::HashMap::new();
        for (_, table) in ENTITY_TABLES {
            let mut stmt = c.prepare(&format!("SELECT data FROM {table} ORDER BY id")).ok()?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .ok()?
                .filter_map(|r| r.ok())
                .filter_map(|s| serde_json::from_str::<Json>(&s).ok())
                .collect::<Vec<_>>();
            tables.insert(table.to_string(), rows);
        }
        Self::assemble(
            misc.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Json::Null),
            tables,
        )
    }

    fn pg_client<'a>(
        url: &str,
        client: &'a Arc<Mutex<Option<postgres::Client>>>,
    ) -> std::sync::MutexGuard<'a, Option<postgres::Client>> {
        let mut guard = client.lock().unwrap();
        if guard.is_none() {
            let mut c = postgres::Client::connect(url, postgres::NoTls)
                .unwrap_or_else(|e| panic!("[cms] 连接 PostgreSQL 失败: {e}"));
            for stmt in Self::ddl(true) {
                let _ = c.batch_execute(&stmt);
            }
            *guard = Some(c);
        }
        guard
    }

    fn load_postgres(
        &self,
        url: &str,
        client: &Arc<Mutex<Option<postgres::Client>>>,
    ) -> Option<Json> {
        // postgres 同步驱动内部 block_on，必须在专用线程跑
        let (url, client) = (url.to_string(), client.clone());
        std::thread::spawn(move || Self::load_postgres_inner(&url, &client))
            .join()
            .unwrap_or(None)
    }

    fn load_postgres_inner(
        url: &str,
        client: &Arc<Mutex<Option<postgres::Client>>>,
    ) -> Option<Json> {
        let mut guard = Self::pg_client(url, client);
        let c = guard.as_mut().unwrap();
        let misc: Option<Json> = c
            .query_opt("SELECT data FROM cms_state WHERE id=1", &[])
            .ok()
            .flatten()
            .map(|r| r.get::<_, Json>(0));
        let mut tables = std::collections::HashMap::new();
        for (_, table) in ENTITY_TABLES {
            let rows = c
                .query(&format!("SELECT data FROM {table} ORDER BY id"), &[])
                .map(|rs| rs.iter().map(|r| r.get::<_, Json>(0)).collect::<Vec<_>>())
                .unwrap_or_default();
            tables.insert(table.to_string(), rows);
        }
        Self::assemble(misc.unwrap_or(Json::Null), tables)
    }

    pub fn save(&self, db: &Json) {
        let (misc, tables) = Self::split(db);
        match self {
            Storage::JsonFile(p) => {
                if let Some(dir) = p.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let tmp = p.with_extension("json.tmp");
                if std::fs::write(&tmp, db.to_string()).is_ok() {
                    let _ = std::fs::rename(&tmp, p);
                }
            }
            Storage::Sqlite { path, conn } => {
                let mut guard = Self::sqlite_conn(path, conn);
                let c = guard.as_mut().unwrap();
                let tx = match c.transaction() {
                    Ok(tx) => tx,
                    Err(e) => {
                        eprintln!("[cms] SQLite 事务失败: {e}");
                        return;
                    }
                };
                let now = crate::full::now();
                let _ = tx.execute(
                    "INSERT INTO cms_state(id,data,updated_at) VALUES(1,?1,?2) \
                     ON CONFLICT(id) DO UPDATE SET data=excluded.data, updated_at=excluded.updated_at",
                    rusqlite::params![misc.to_string(), now],
                );
                for (table, items) in &tables {
                    // 增量写入：只 upsert 变化行、删除消失行（不再整表重写）
                    let existing: std::collections::HashMap<i64, String> = {
                        let mut stmt = match tx.prepare(&format!("SELECT id, hash FROM {table}")) {
                            Ok(s) => s,
                            Err(_) => continue,
                        };
                        let rows = stmt.query_map([], |r| {
                            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default()))
                        });
                        match rows {
                            Ok(rs) => rs.filter_map(|r| r.ok()).collect(),
                            Err(_) => Default::default(),
                        }
                    };
                    let mut keep = std::collections::HashSet::new();
                    for item in items {
                        let (id, site, slug, status) = Self::row_cols(item);
                        keep.insert(id);
                        let hash = Self::row_hash(item);
                        if existing.get(&id) == Some(&hash) {
                            continue;
                        }
                        let _ = tx.execute(
                            &format!("INSERT INTO {table}(id,site_slug,slug,status,hash,data) VALUES(?1,?2,?3,?4,?5,?6) \
                                      ON CONFLICT(id) DO UPDATE SET site_slug=excluded.site_slug, slug=excluded.slug, \
                                      status=excluded.status, hash=excluded.hash, data=excluded.data"),
                            rusqlite::params![id, site, slug, status, hash, item.to_string()],
                        );
                    }
                    for id in existing.keys() {
                        if !keep.contains(id) {
                            let _ = tx.execute(&format!("DELETE FROM {table} WHERE id=?1"), [id]);
                        }
                    }
                }
                if let Err(e) = tx.commit() {
                    eprintln!("[cms] SQLite 提交失败: {e}");
                }
            }
            Storage::Postgres { url, client } => {
                let (url, client, misc, tables) =
                    (url.clone(), client.clone(), misc, tables);
                let _ = std::thread::spawn(move || {
                let mut guard = Self::pg_client(&url, &client);
                let c = guard.as_mut().unwrap();
                let mut tx = match c.transaction() {
                    Ok(tx) => tx,
                    Err(e) => {
                        eprintln!("[cms] PostgreSQL 事务失败: {e}");
                        return;
                    }
                };
                let now = crate::full::now();
                let _ = tx.execute(
                    "INSERT INTO cms_state(id,data,updated_at) VALUES(1,$1,$2) \
                     ON CONFLICT(id) DO UPDATE SET data=excluded.data, updated_at=excluded.updated_at",
                    &[&misc, &now],
                );
                for (table, items) in &tables {
                    let existing: std::collections::HashMap<i64, String> = tx
                        .query(&format!("SELECT id, hash FROM {table}"), &[])
                        .map(|rs| rs.iter().map(|r| {
                            (r.get::<_, i64>(0), r.get::<_, Option<String>>(1).unwrap_or_default())
                        }).collect())
                        .unwrap_or_default();
                    let mut keep = std::collections::HashSet::new();
                    for item in items {
                        let (id, site, slug, status) = Self::row_cols(item);
                        keep.insert(id);
                        let hash = Self::row_hash(item);
                        if existing.get(&id) == Some(&hash) {
                            continue;
                        }
                        let _ = tx.execute(
                            &format!(
                                "INSERT INTO {table}(id,site_slug,slug,status,hash,data) VALUES($1,$2,$3,$4,$5,$6) \
                                 ON CONFLICT(id) DO UPDATE SET site_slug=excluded.site_slug, slug=excluded.slug, \
                                 status=excluded.status, hash=excluded.hash, data=excluded.data"
                            ),
                            &[&id, &site, &slug, &status, &hash, item],
                        );
                    }
                    for id in existing.keys() {
                        if !keep.contains(id) {
                            let _ = tx.execute(&format!("DELETE FROM {table} WHERE id=$1"), &[id]);
                        }
                    }
                }
                if let Err(e) = tx.commit() {
                    eprintln!("[cms] PostgreSQL 提交失败: {e}");
                }
                }).join();
            }
        }
    }
}
