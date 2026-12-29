use crate::providers::ProviderMeta;
use crate::types::{
    City, CustomAlertRule, ProviderConfigUpdate, ProviderForecast, PwsObservation, SourcePrior,
};
use anyhow::{Context, Result};
use chrono::Utc;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
const KEYRING_SERVICE: &str = "com.aethercast.weathervisualizer";

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn os_set_secret(account: &str, value: Option<&str>) -> bool {
    let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, account) else {
        return false;
    };
    match value {
        Some(v) if !v.trim().is_empty() => entry.set_password(v.trim()).is_ok(),
        _ => {
            let _ = entry.delete_credential();
            true
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn os_set_secret(_account: &str, _value: Option<&str>) -> bool {
    false
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn os_get_secret(account: &str) -> Option<String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account).ok()?;
    entry.get_password().ok().filter(|s| !s.trim().is_empty())
}

#[cfg(any(target_os = "ios", target_os = "android"))]
fn os_get_secret(_account: &str) -> Option<String> {
    None
}

/// Secure secret vault: prefers native OS Keychain (macOS Keychain / Windows Credential Manager /
/// Linux Secret Service) and falls back cleanly in mobile/headless/CI/in-memory environments.
pub struct SecretVault {
    use_os_keyring: bool,
}

impl SecretVault {
    pub fn new(use_os_keyring: bool) -> Self {
        Self { use_os_keyring }
    }

    pub fn backend_label(&self) -> &'static str {
        if self.use_os_keyring {
            "OS Keychain"
        } else {
            "App Sandbox DB"
        }
    }

    pub fn set_secret(&self, account: &str, value: Option<&str>) -> bool {
        if !self.use_os_keyring {
            return false;
        }
        os_set_secret(account, value)
    }

    pub fn get_secret(&self, account: &str) -> Option<String> {
        if !self.use_os_keyring {
            return None;
        }
        os_get_secret(account)
    }
}

#[derive(Debug, Clone)]
pub struct StoredProviderConfig {
    pub provider_id: String,
    pub enabled: bool,
    pub api_key: Option<String>,
    pub base_weight: f64,
}

#[derive(Debug, Clone)]
pub struct StoredSnapshotRow {
    pub city_id: String,
    pub provider_id: String,
    pub issued_at_utc: i64,
    pub target_time_utc: i64,
    pub lead_hours: i64,
    pub temp_c: Option<f64>,
}

pub struct Storage {
    conn: Mutex<Connection>,
    vault: SecretVault,
}

impl Storage {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(path).context("Failed to open SQLite database")?;
        let use_keyring = cfg!(not(any(target_os = "ios", target_os = "android")))
            && std::env::var("AETHERCAST_DISABLE_KEYRING")
                .map(|v| v != "1" && v.to_lowercase() != "true")
                .unwrap_or(true);
        let storage = Self {
            conn: Mutex::new(conn),
            vault: SecretVault::new(use_keyring),
        };
        storage.init_schema()?;
        storage.seed_default_cities()?;
        storage.prune_old_records(30);
        Ok(storage)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let storage = Self {
            conn: Mutex::new(conn),
            vault: SecretVault::new(false),
        };
        storage.init_schema()?;
        storage.seed_default_cities()?;
        Ok(storage)
    }

    pub fn key_storage_backend(&self) -> &'static str {
        self.vault.backend_label()
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS cities (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                local_name TEXT,
                country TEXT NOT NULL,
                country_code TEXT NOT NULL,
                admin1 TEXT,
                lat REAL NOT NULL,
                lon REAL NOT NULL,
                elevation_m REAL NOT NULL DEFAULT 0.0,
                timezone TEXT NOT NULL DEFAULT 'UTC',
                group_tag TEXT NOT NULL DEFAULT 'Default',
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS provider_configs (
                provider_id TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL,
                api_key TEXT,
                base_weight REAL NOT NULL DEFAULT 1.0
            );

            CREATE TABLE IF NOT EXISTS provider_cache (
                cache_key TEXT PRIMARY KEY,
                payload_json TEXT NOT NULL,
                updated_at_utc INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS source_priors (
                city_id TEXT NOT NULL,
                provider_id TEXT NOT NULL,
                weight REAL NOT NULL,
                bias_c REAL NOT NULL DEFAULT 0.0,
                mae_temp_c REAL,
                sample_count INTEGER NOT NULL DEFAULT 0,
                updated_at_utc INTEGER NOT NULL,
                harmonic_b0 REAL NOT NULL DEFAULT 0.0,
                harmonic_b1_cos REAL NOT NULL DEFAULT 0.0,
                harmonic_b2_sin REAL NOT NULL DEFAULT 0.0,
                has_harmonic INTEGER NOT NULL DEFAULT 0,
                conformal_scale REAL NOT NULL DEFAULT 1.0,
                cqr_pad_c REAL NOT NULL DEFAULT 0.0,
                PRIMARY KEY (city_id, provider_id)
            );

            CREATE TABLE IF NOT EXISTS forecast_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                city_id TEXT NOT NULL,
                provider_id TEXT NOT NULL,
                issued_at_utc INTEGER NOT NULL,
                target_time_utc INTEGER NOT NULL,
                lead_hours INTEGER NOT NULL,
                temp_c REAL,
                precip_mm REAL,
                wind_speed_ms REAL
            );

            CREATE INDEX IF NOT EXISTS idx_snapshots_city_target
                ON forecast_snapshots(city_id, target_time_utc);

            CREATE TABLE IF NOT EXISTS alert_rules (
                id TEXT PRIMARY KEY,
                city_id TEXT NOT NULL,
                metric TEXT NOT NULL,
                threshold REAL NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                label TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS pws_observations (
                city_id TEXT PRIMARY KEY,
                station_name TEXT NOT NULL,
                observed_at_utc INTEGER NOT NULL,
                temp_c REAL NOT NULL,
                dew_point_c REAL,
                humidity_pct REAL,
                wind_speed_ms REAL,
                pressure_hpa REAL,
                source TEXT NOT NULL DEFAULT 'http'
            );
            ",
        )?;

        // Idempotent migration for existing v2.0 DBs lacking the new harmonic / conformal columns
        let alter_stmts = [
            "ALTER TABLE source_priors ADD COLUMN harmonic_b0 REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE source_priors ADD COLUMN harmonic_b1_cos REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE source_priors ADD COLUMN harmonic_b2_sin REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE source_priors ADD COLUMN has_harmonic INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE source_priors ADD COLUMN conformal_scale REAL NOT NULL DEFAULT 1.0",
            "ALTER TABLE source_priors ADD COLUMN cqr_pad_c REAL NOT NULL DEFAULT 0.0",
        ];
        for sql in alter_stmts {
            let _ = conn.execute(sql, []);
        }
        Ok(())
    }

    pub fn prune_old_records(&self, retention_days: i64) {
        let cutoff = Utc::now().timestamp() - retention_days.max(1) * 86400;
        let conn = self.conn.lock();
        let _ = conn.execute(
            "DELETE FROM provider_cache WHERE updated_at_utc < ?1",
            params![cutoff],
        );
        let _ = conn.execute(
            "DELETE FROM forecast_snapshots WHERE issued_at_utc < ?1",
            params![cutoff],
        );
    }

    fn seed_default_cities(&self) -> Result<()> {
        let conn = self.conn.lock();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM cities", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }
        let defaults = vec![
            City {
                id: "city-beijing".to_string(),
                name: "Beijing".to_string(),
                local_name: Some("北京".to_string()),
                country: "China".to_string(),
                country_code: "CN".to_string(),
                admin1: Some("Beijing".to_string()),
                lat: 39.9042,
                lon: 116.4074,
                elevation_m: 49.0,
                timezone: "Asia/Shanghai".to_string(),
                group_tag: "China".to_string(),
                sort_order: 0,
            },
            City {
                id: "city-shanghai".to_string(),
                name: "Shanghai".to_string(),
                local_name: Some("上海".to_string()),
                country: "China".to_string(),
                country_code: "CN".to_string(),
                admin1: Some("Shanghai".to_string()),
                lat: 31.2304,
                lon: 121.4737,
                elevation_m: 4.0,
                timezone: "Asia/Shanghai".to_string(),
                group_tag: "China".to_string(),
                sort_order: 1,
            },
            City {
                id: "city-lhasa".to_string(),
                name: "Lhasa".to_string(),
                local_name: Some("拉萨".to_string()),
                country: "China".to_string(),
                country_code: "CN".to_string(),
                admin1: Some("Tibet".to_string()),
                lat: 29.6525,
                lon: 91.1721,
                elevation_m: 3656.0,
                timezone: "Asia/Shanghai".to_string(),
                group_tag: "Plateau".to_string(),
                sort_order: 2,
            },
            City {
                id: "city-newyork".to_string(),
                name: "New York".to_string(),
                local_name: Some("纽约".to_string()),
                country: "United States".to_string(),
                country_code: "US".to_string(),
                admin1: Some("New York".to_string()),
                lat: 40.7128,
                lon: -74.0060,
                elevation_m: 10.0,
                timezone: "America/New_York".to_string(),
                group_tag: "Global".to_string(),
                sort_order: 3,
            },
            City {
                id: "city-london".to_string(),
                name: "London".to_string(),
                local_name: Some("伦敦".to_string()),
                country: "United Kingdom".to_string(),
                country_code: "GB".to_string(),
                admin1: Some("England".to_string()),
                lat: 51.5074,
                lon: -0.1278,
                elevation_m: 11.0,
                timezone: "Europe/London".to_string(),
                group_tag: "Global".to_string(),
                sort_order: 4,
            },
            City {
                id: "city-tokyo".to_string(),
                name: "Tokyo".to_string(),
                local_name: Some("东京".to_string()),
                country: "Japan".to_string(),
                country_code: "JP".to_string(),
                admin1: Some("Tokyo".to_string()),
                lat: 35.6762,
                lon: 139.6503,
                elevation_m: 40.0,
                timezone: "Asia/Tokyo".to_string(),
                group_tag: "Global".to_string(),
                sort_order: 5,
            },
        ];

        for c in defaults {
            conn.execute(
                "INSERT INTO cities (id, name, local_name, country, country_code, admin1, lat, lon, elevation_m, timezone, group_tag, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    c.id,
                    c.name,
                    c.local_name,
                    c.country,
                    c.country_code,
                    c.admin1,
                    c.lat,
                    c.lon,
                    c.elevation_m,
                    c.timezone,
                    c.group_tag,
                    c.sort_order
                ],
            )?;
        }
        Ok(())
    }

    pub fn ensure_provider_defaults(&self, metas: &[ProviderMeta]) -> Result<()> {
        let conn = self.conn.lock();
        for m in metas {
            conn.execute(
                "INSERT OR IGNORE INTO provider_configs (provider_id, enabled, api_key, base_weight)
                 VALUES (?1, ?2, NULL, ?3)",
                params![m.id, if m.default_enabled { 1 } else { 0 }, m.default_weight],
            )?;
        }
        Ok(())
    }

    pub fn list_cities(&self) -> Result<Vec<City>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, local_name, country, country_code, admin1, lat, lon, elevation_m, timezone, group_tag, sort_order
             FROM cities ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(City {
                id: r.get(0)?,
                name: r.get(1)?,
                local_name: r.get(2)?,
                country: r.get(3)?,
                country_code: r.get(4)?,
                admin1: r.get(5)?,
                lat: r.get(6)?,
                lon: r.get(7)?,
                elevation_m: r.get(8)?,
                timezone: r.get(9)?,
                group_tag: r.get(10)?,
                sort_order: r.get(11)?,
            })
        })?;
        let mut out = Vec::new();
        for c in rows {
            out.push(c?);
        }
        Ok(out)
    }

    pub fn get_city(&self, city_id: &str) -> Result<Option<City>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, name, local_name, country, country_code, admin1, lat, lon, elevation_m, timezone, group_tag, sort_order
             FROM cities WHERE id = ?1",
            params![city_id],
            |r| {
                Ok(City {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    local_name: r.get(2)?,
                    country: r.get(3)?,
                    country_code: r.get(4)?,
                    admin1: r.get(5)?,
                    lat: r.get(6)?,
                    lon: r.get(7)?,
                    elevation_m: r.get(8)?,
                    timezone: r.get(9)?,
                    group_tag: r.get(10)?,
                    sort_order: r.get(11)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn upsert_city(&self, city: &City) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO cities (id, name, local_name, country, country_code, admin1, lat, lon, elevation_m, timezone, group_tag, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                city.id,
                city.name,
                city.local_name,
                city.country,
                city.country_code,
                city.admin1,
                city.lat,
                city.lon,
                city.elevation_m,
                city.timezone,
                city.group_tag,
                city.sort_order
            ],
        )?;
        Ok(())
    }

    pub fn reorder_cities(&self, ordered_ids: &[String]) -> Result<Vec<City>> {
        {
            let conn = self.conn.lock();
            for (idx, cid) in ordered_ids.iter().enumerate() {
                let _ = conn.execute(
                    "UPDATE cities SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i32, cid],
                );
            }
        }
        self.list_cities()
    }

    pub fn delete_city(&self, city_id: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM cities WHERE id = ?1", params![city_id])?;
        Ok(())
    }

    pub fn get_provider_configs(&self) -> Result<HashMap<String, StoredProviderConfig>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT provider_id, enabled, api_key, base_weight FROM provider_configs",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(StoredProviderConfig {
                provider_id: r.get(0)?,
                enabled: r.get::<_, i32>(1)? != 0,
                api_key: r.get(2)?,
                base_weight: r.get(3)?,
            })
        })?;
        let mut out = HashMap::new();
        for item in rows {
            let mut cfg = item?;
            // Prefer OS Keychain secret; migrate/fallback to DB if present
            let account = format!("provider:{}", cfg.provider_id);
            if let Some(kc_secret) = self.vault.get_secret(&account) {
                cfg.api_key = Some(kc_secret);
            }
            out.insert(cfg.provider_id.clone(), cfg);
        }
        Ok(out)
    }

    pub fn update_provider_config(&self, upd: &ProviderConfigUpdate) -> Result<()> {
        let conn = self.conn.lock();
        let current: Option<(i32, Option<String>, f64)> = conn
            .query_row(
                "SELECT enabled, api_key, base_weight FROM provider_configs WHERE provider_id = ?1",
                params![upd.provider_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (mut enabled, mut db_api_key, mut weight) = current.unwrap_or((0, None, 1.0));
        if let Some(e) = upd.enabled {
            enabled = if e { 1 } else { 0 };
        }
        if let Some(ref k) = upd.api_key {
            let trimmed = k.trim();
            let account = format!("provider:{}", upd.provider_id);
            if trimmed.is_empty() {
                self.vault.set_secret(&account, None);
                db_api_key = None;
            } else if self.vault.set_secret(&account, Some(trimmed)) {
                // Stored securely in OS Keychain — wipe plaintext from SQLite!
                db_api_key = None;
            } else {
                db_api_key = Some(trimmed.to_string());
            }
        }
        if let Some(w) = upd.base_weight {
            weight = w.clamp(0.1, 3.0);
        }
        conn.execute(
            "INSERT OR REPLACE INTO provider_configs (provider_id, enabled, api_key, base_weight)
             VALUES (?1, ?2, ?3, ?4)",
            params![upd.provider_id, enabled, db_api_key, weight],
        )?;
        Ok(())
    }

    pub fn get_l2_cache(&self, cache_key: &str) -> Option<(ProviderForecast, i64)> {
        let conn = self.conn.lock();
        let row: Option<(String, i64)> = conn
            .query_row(
                "SELECT payload_json, updated_at_utc FROM provider_cache WHERE cache_key = ?1",
                params![cache_key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten();
        let (json_str, ts) = row?;
        let pf: ProviderForecast = serde_json::from_str(&json_str).ok()?;
        Some((pf, ts))
    }

    pub fn put_l2_cache(&self, cache_key: &str, pf: &ProviderForecast) {
        if let Ok(json_str) = serde_json::to_string(pf) {
            let conn = self.conn.lock();
            let _ = conn.execute(
                "INSERT OR REPLACE INTO provider_cache (cache_key, payload_json, updated_at_utc)
                 VALUES (?1, ?2, ?3)",
                params![cache_key, json_str, Utc::now().timestamp()],
            );
        }
    }

    pub fn clear_l2_cache(&self) {
        let conn = self.conn.lock();
        let _ = conn.execute("DELETE FROM provider_cache", []);
    }

    pub fn get_source_priors(
        &self,
        city_id: &str,
        configs: &HashMap<String, StoredProviderConfig>,
    ) -> HashMap<String, SourcePrior> {
        let mut out = HashMap::new();
        for (pid, cfg) in configs {
            out.insert(
                pid.clone(),
                SourcePrior {
                    weight: cfg.base_weight,
                    bias_c: 0.0,
                    harmonic_b0: 0.0,
                    harmonic_b1_cos: 0.0,
                    harmonic_b2_sin: 0.0,
                    has_harmonic: false,
                    conformal_scale: 1.0,
                    cqr_pad_c: 0.0,
                    mae_temp_c: None,
                    sample_count: 0,
                    is_learned: false,
                },
            );
        }
        let conn = self.conn.lock();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT provider_id, weight, bias_c, mae_temp_c, sample_count,
                    harmonic_b0, harmonic_b1_cos, harmonic_b2_sin, has_harmonic, conformal_scale, cqr_pad_c
             FROM source_priors WHERE city_id = ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![city_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    SourcePrior {
                        weight: r.get(1)?,
                        bias_c: r.get(2)?,
                        mae_temp_c: r.get(3)?,
                        sample_count: r.get::<_, i64>(4)? as usize,
                        harmonic_b0: r.get(5)?,
                        harmonic_b1_cos: r.get(6)?,
                        harmonic_b2_sin: r.get(7)?,
                        has_harmonic: r.get::<_, i32>(8)? != 0,
                        conformal_scale: r.get(9)?,
                        cqr_pad_c: r.get(10)?,
                        is_learned: true,
                    },
                ))
            }) {
                for item in rows.flatten() {
                    out.insert(item.0, item.1);
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_source_prior(
        &self,
        city_id: &str,
        provider_id: &str,
        weight: f64,
        bias_c: f64,
        mae_temp_c: f64,
        sample_count: usize,
        harmonic: (f64, f64, f64),
        conformal_scale: f64,
        cqr_pad_c: f64,
    ) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO source_priors
             (city_id, provider_id, weight, bias_c, mae_temp_c, sample_count, updated_at_utc,
              harmonic_b0, harmonic_b1_cos, harmonic_b2_sin, has_harmonic, conformal_scale, cqr_pad_c)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?12)",
            params![
                city_id,
                provider_id,
                weight,
                bias_c,
                mae_temp_c,
                sample_count as i64,
                Utc::now().timestamp(),
                harmonic.0,
                harmonic.1,
                harmonic.2,
                conformal_scale.clamp(0.7, 2.5),
                cqr_pad_c.clamp(0.0, 4.0)
            ],
        )?;
        Ok(())
    }

    pub fn reset_city_priors(&self, city_id: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM source_priors WHERE city_id = ?1", params![city_id])?;
        Ok(())
    }

    pub fn record_snapshots(&self, city_id: &str, pf: &ProviderForecast) {
        let now = Utc::now().timestamp();
        let target_leads = [6_i64, 24, 48, 72];
        let conn = self.conn.lock();
        // Avoid duplicating snapshots within the same 2-hour window
        let recent: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM forecast_snapshots
                 WHERE city_id = ?1 AND provider_id = ?2 AND issued_at_utc > ?3",
                params![city_id, pf.provider_id, now - 7200],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if recent > 0 {
            return;
        }
        for lead_h in target_leads {
            let target = ((now + lead_h * 3600) / 3600) * 3600;
            if let Some(pt) = pf.hourly.iter().find(|p| (p.timestamp - target).abs() <= 1800) {
                let _ = conn.execute(
                    "INSERT INTO forecast_snapshots (city_id, provider_id, issued_at_utc, target_time_utc, lead_hours, temp_c, precip_mm, wind_speed_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        city_id,
                        pf.provider_id,
                        now,
                        pt.timestamp,
                        lead_h,
                        pt.temp_c,
                        pt.precip_mm,
                        pt.wind_speed_ms
                    ],
                );
            }
        }
    }

    pub fn list_snapshots_for_city(&self, city_id: &str) -> Vec<StoredSnapshotRow> {
        let conn = self.conn.lock();
        let Ok(mut stmt) = conn.prepare(
            "SELECT city_id, provider_id, issued_at_utc, target_time_utc, lead_hours, temp_c
             FROM forecast_snapshots WHERE city_id = ?1 ORDER BY target_time_utc DESC LIMIT 2000",
        ) else {
            return vec![];
        };
        let Ok(rows) = stmt.query_map(params![city_id], |r| {
            Ok(StoredSnapshotRow {
                city_id: r.get(0)?,
                provider_id: r.get(1)?,
                issued_at_utc: r.get(2)?,
                target_time_utc: r.get(3)?,
                lead_hours: r.get(4)?,
                temp_c: r.get(5)?,
            })
        }) else {
            return vec![];
        };
        rows.flatten().collect()
    }

    // --- Custom Alert Rules ---
    pub fn list_alert_rules(&self, city_id: Option<&str>) -> Result<Vec<CustomAlertRule>> {
        let conn = self.conn.lock();
        let mut out = Vec::new();
        if let Some(cid) = city_id {
            let mut stmt = conn.prepare(
                "SELECT id, city_id, metric, threshold, enabled, label FROM alert_rules WHERE city_id = ?1",
            )?;
            let rows = stmt.query_map(params![cid], |r| {
                Ok(CustomAlertRule {
                    id: r.get(0)?,
                    city_id: r.get(1)?,
                    metric: r.get(2)?,
                    threshold: r.get(3)?,
                    enabled: r.get::<_, i32>(4)? != 0,
                    label: r.get(5)?,
                })
            })?;
            for item in rows {
                out.push(item?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, city_id, metric, threshold, enabled, label FROM alert_rules ORDER BY city_id, id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(CustomAlertRule {
                    id: r.get(0)?,
                    city_id: r.get(1)?,
                    metric: r.get(2)?,
                    threshold: r.get(3)?,
                    enabled: r.get::<_, i32>(4)? != 0,
                    label: r.get(5)?,
                })
            })?;
            for item in rows {
                out.push(item?);
            }
        }
        Ok(out)
    }

    pub fn upsert_alert_rule(&self, rule: &CustomAlertRule) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO alert_rules (id, city_id, metric, threshold, enabled, label)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                rule.id,
                rule.city_id,
                rule.metric,
                rule.threshold,
                if rule.enabled { 1 } else { 0 },
                rule.label
            ],
        )?;
        Ok(())
    }

    pub fn delete_alert_rule(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM alert_rules WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn upsert_pws_observation(&self, obs: &PwsObservation) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO pws_observations
                (city_id, station_name, observed_at_utc, temp_c, dew_point_c, humidity_pct, wind_speed_ms, pressure_hpa, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                obs.city_id,
                obs.station_name,
                obs.observed_at_utc,
                obs.temp_c,
                obs.dew_point_c,
                obs.humidity_pct,
                obs.wind_speed_ms,
                obs.pressure_hpa,
                obs.source,
            ],
        )?;
        Ok(())
    }

    pub fn get_latest_pws_observation(&self, city_id: &str) -> Result<Option<PwsObservation>> {
        let conn = self.conn.lock();
        let row = conn
            .query_row(
                "SELECT city_id, station_name, observed_at_utc, temp_c, dew_point_c, humidity_pct, wind_speed_ms, pressure_hpa, source
                 FROM pws_observations WHERE city_id = ?1",
                params![city_id],
                |r| {
                    Ok(PwsObservation {
                        city_id: r.get(0)?,
                        station_name: r.get(1)?,
                        observed_at_utc: r.get(2)?,
                        temp_c: r.get(3)?,
                        dew_point_c: r.get(4)?,
                        humidity_pct: r.get(5)?,
                        wind_speed_ms: r.get(6)?,
                        pressure_hpa: r.get(7)?,
                        source: r.get(8)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }
}
