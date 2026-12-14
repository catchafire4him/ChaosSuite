use crate::core::paths;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedTestRecord {
    pub id: i64,
    pub created_at: String,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub connection_type: String,
    pub link_speed_mbps: Option<u64>,
    pub plan_down_mbps: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkDevice {
    pub mac: String,
    pub ip: String,
    pub hostname: String,
    pub vendor: String,
    pub nickname: String,
    pub first_seen: String,
    pub last_seen: String,
    pub is_new: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetPlan {
    pub plan_down_mbps: Option<f64>,
    pub plan_up_mbps: Option<f64>,
}

pub struct NetDb {
    conn: Mutex<Connection>,
}

impl NetDb {
    pub fn init() -> Result<Self, String> {
        let db_path = paths::net_dir().join("net.db");
        let conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS speed_tests (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at      TEXT NOT NULL,
                download_mbps   REAL NOT NULL,
                upload_mbps     REAL NOT NULL,
                ping_ms         REAL NOT NULL,
                jitter_ms       REAL NOT NULL,
                connection_type TEXT NOT NULL,
                link_speed_mbps INTEGER,
                plan_down_mbps  REAL
            );
            CREATE TABLE IF NOT EXISTS devices (
                mac        TEXT PRIMARY KEY,
                ip         TEXT NOT NULL,
                hostname   TEXT NOT NULL DEFAULT '',
                vendor     TEXT NOT NULL DEFAULT 'Unknown',
                nickname   TEXT NOT NULL DEFAULT '',
                first_seen TEXT NOT NULL,
                last_seen  TEXT NOT NULL,
                is_known   INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS oui_cache (
                prefix TEXT PRIMARY KEY,
                vendor TEXT NOT NULL
            );
            "#,
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn get_plan(&self) -> NetPlan {
        let Ok(conn) = self.conn.lock() else {
            return NetPlan::default();
        };
        let get = |k: &str| -> Option<f64> {
            conn.query_row("SELECT value FROM settings WHERE key = ?1", params![k], |r| {
                r.get::<_, String>(0)
            })
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| *v > 0.0)
        };
        NetPlan {
            plan_down_mbps: get("plan_down_mbps"),
            plan_up_mbps: get("plan_up_mbps"),
        }
    }

    pub fn set_plan(&self, plan: &NetPlan) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let save = |k: &str, v: Option<f64>| -> Result<(), String> {
            match v.filter(|x| *x > 0.0) {
                Some(val) => conn
                    .execute(
                        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        params![k, val.to_string()],
                    )
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                None => conn
                    .execute("DELETE FROM settings WHERE key = ?1", params![k])
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            }
        };
        save("plan_down_mbps", plan.plan_down_mbps)?;
        save("plan_up_mbps", plan.plan_up_mbps)?;
        Ok(())
    }

    pub fn insert_speed_test(&self, rec: &SpeedTestRecord) -> Result<SpeedTestRecord, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO speed_tests (created_at, download_mbps, upload_mbps, ping_ms, jitter_ms, connection_type, link_speed_mbps, plan_down_mbps)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rec.created_at,
                rec.download_mbps,
                rec.upload_mbps,
                rec.ping_ms,
                rec.jitter_ms,
                rec.connection_type,
                rec.link_speed_mbps.map(|v| v as i64),
                rec.plan_down_mbps,
            ],
        )
        .map_err(|e| e.to_string())?;
        let mut out = rec.clone();
        out.id = conn.last_insert_rowid();
        Ok(out)
    }

    pub fn list_speed_tests(&self, limit: i64) -> Result<Vec<SpeedTestRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, created_at, download_mbps, upload_mbps, ping_ms, jitter_ms, connection_type, link_speed_mbps, plan_down_mbps
                 FROM speed_tests ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit], |r| {
                Ok(SpeedTestRecord {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    download_mbps: r.get(2)?,
                    upload_mbps: r.get(3)?,
                    ping_ms: r.get(4)?,
                    jitter_ms: r.get(5)?,
                    connection_type: r.get(6)?,
                    link_speed_mbps: r.get::<_, Option<i64>>(7)?.map(|v| v as u64),
                    plan_down_mbps: r.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn upsert_device(
        &self,
        mac: &str,
        ip: &str,
        hostname: &str,
        vendor: &str,
    ) -> Result<NetworkDevice, String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let existing: Option<(String, String, i64)> = conn
            .query_row(
                "SELECT nickname, first_seen, is_known FROM devices WHERE mac = ?1",
                params![mac],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok();

        match existing {
            Some((nickname, first_seen, is_known)) => {
                conn.execute(
                    "UPDATE devices SET ip = ?2, hostname = CASE WHEN ?3 != '' THEN ?3 ELSE hostname END, vendor = ?4, last_seen = ?5, is_known = 1 WHERE mac = ?1",
                    params![mac, ip, hostname, vendor, now],
                )
                .map_err(|e| e.to_string())?;
                Ok(NetworkDevice {
                    mac: mac.to_string(),
                    ip: ip.to_string(),
                    hostname: hostname.to_string(),
                    vendor: vendor.to_string(),
                    nickname,
                    first_seen,
                    last_seen: now,
                    is_new: is_known == 0,
                })
            }
            None => {
                conn.execute(
                    "INSERT INTO devices (mac, ip, hostname, vendor, nickname, first_seen, last_seen, is_known)
                     VALUES (?1, ?2, ?3, ?4, '', ?5, ?5, 0)",
                    params![mac, ip, hostname, vendor, now],
                )
                .map_err(|e| e.to_string())?;
                Ok(NetworkDevice {
                    mac: mac.to_string(),
                    ip: ip.to_string(),
                    hostname: hostname.to_string(),
                    vendor: vendor.to_string(),
                    nickname: String::new(),
                    first_seen: now.clone(),
                    last_seen: now,
                    is_new: true,
                })
            }
        }
    }

    pub fn list_devices(&self) -> Result<Vec<NetworkDevice>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT mac, ip, hostname, vendor, nickname, first_seen, last_seen, is_known
                 FROM devices ORDER BY last_seen DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let is_known: i64 = r.get(7)?;
                Ok(NetworkDevice {
                    mac: r.get(0)?,
                    ip: r.get(1)?,
                    hostname: r.get(2)?,
                    vendor: r.get(3)?,
                    nickname: r.get(4)?,
                    first_seen: r.get(5)?,
                    last_seen: r.get(6)?,
                    is_new: is_known == 0,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn set_device_nickname(&self, mac: &str, nickname: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE devices SET nickname = ?2, is_known = 1 WHERE mac = ?1",
            params![mac, nickname.trim()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_cached_vendor(&self, prefix: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT vendor FROM oui_cache WHERE prefix = ?1",
            params![prefix],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn cache_vendor(&self, prefix: &str, vendor: &str) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute(
                "INSERT INTO oui_cache (prefix, vendor) VALUES (?1, ?2) ON CONFLICT(prefix) DO UPDATE SET vendor = excluded.vendor",
                params![prefix, vendor],
            );
        }
    }
}
