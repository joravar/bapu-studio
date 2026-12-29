//! Local persistence: collections, environments, database connections, and history are stored
//! as plain JSON files under the OS app-data directory (via the `directories` crate), rather
//! than Electron's `localStorage`. This is a deliberate improvement, not just a port: plain
//! files are easy to back up, inspect, and (for collections) sync to a git-tracked folder --
//! continuing the "git-friendly collection storage" feature from the Electron app.
//!
//! Anything secret-bearing is never written into these JSON files. `save_databases`,
//! `save_collections`, `save_environments`, and `save_globals` route secret fields through
//! `crate::secrets` (OS keychain) before serializing, and their corresponding `load_*` methods
//! rehydrate them on read. `{{VARIABLE}}` placeholders are left intact so references remain
//! portable.

use crate::secrets;
use crate::types::{
    AuthConfig, Collection, CookieEntry, DatabaseConnection, Environment, HistoryItem,
    KeyValuePair, SqlScriptTab, SqlSnippet,
};
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UiPrefs {
    pub dark_mode: bool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self { dark_mode: true }
    }
}

/// Returns `true` if `s` is a `{{VAR}}` template reference rather than a raw secret value.
pub(crate) fn is_template_placeholder(s: &str) -> bool {
    let t = s.trim();
    t.starts_with("{{") && t.ends_with("}}") && t.len() > 4
}

/// Returns `true` when a database connection string appears to embed a literal password/token.
pub(crate) fn connection_string_has_credentials(cs: &str) -> bool {
    if is_template_placeholder(cs) {
        return false;
    }
    let lower = cs.to_ascii_lowercase();
    if lower.contains("password=") || lower.contains("pwd=") {
        return true;
    }
    // URI form: scheme://user:pass@host
    if let Some((_, rest)) = cs.split_once("://") {
        if let Some((authority, _)) = rest.split_once('@') {
            if authority.contains(':') {
                return true;
            }
        }
    }
    false
}

/// Persists an optional secret to the OS keychain if non-empty (and not a `{{VAR}}` placeholder),
/// or deletes any stale keychain entry when cleared. Returns `Ok(true)` if stored in keychain
/// (meaning the caller should strip the plaintext value from disk JSON).
fn sync_optional_secret(key: &str, value: Option<&str>) -> Result<bool> {
    match value {
        Some(v) if !v.is_empty() && !is_template_placeholder(v) => {
            secrets::set_secret(key, v)
                .with_context(|| format!("storing secret `{key}` in OS keychain"))?;
            Ok(true)
        }
        _ => {
            let _ = secrets::delete_secret(key);
            Ok(false)
        }
    }
}

fn rehydrate_auth_config(req_id: &str, auth: &mut AuthConfig) {
    let fields: [(&str, &mut Option<String>); 7] = [
        ("token", &mut auth.token),
        ("password", &mut auth.password),
        ("api_key_value", &mut auth.api_key_value),
        ("oauth_client_secret", &mut auth.oauth_client_secret),
        ("aws_secret_key", &mut auth.aws_secret_key),
        ("aws_session_token", &mut auth.aws_session_token),
        ("jwt_secret", &mut auth.jwt_secret),
    ];
    for (name, slot) in fields {
        if slot.is_none() {
            if let Ok(val) = secrets::get_secret(&format!("req:{req_id}:{name}")) {
                *slot = Some(val);
            }
        }
    }
}

fn sanitize_auth_config(req_id: &str, auth: &mut AuthConfig) -> Result<()> {
    let fields: [(&str, &mut Option<String>); 7] = [
        ("token", &mut auth.token),
        ("password", &mut auth.password),
        ("api_key_value", &mut auth.api_key_value),
        ("oauth_client_secret", &mut auth.oauth_client_secret),
        ("aws_secret_key", &mut auth.aws_secret_key),
        ("aws_session_token", &mut auth.aws_session_token),
        ("jwt_secret", &mut auth.jwt_secret),
    ];
    for (name, slot) in fields {
        let key = format!("req:{req_id}:{name}");
        if sync_optional_secret(&key, slot.as_deref())? {
            *slot = None;
        }
    }
    Ok(())
}

pub struct Storage {
    data_dir: PathBuf,
}

impl Storage {
    pub fn new() -> Result<Self> {
        let data_dir = directories::ProjectDirs::from("dev", "bapustudio", "Bapu Studio")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .unwrap_or_else(|| std::env::temp_dir().join("bapu-studio-data"));
        fs::create_dir_all(&data_dir)
            .with_context(|| format!("creating app data directory at {}", data_dir.display()))?;
        Ok(Self { data_dir })
    }

    fn path(&self, file: &str) -> PathBuf {
        self.data_dir.join(file)
    }

    pub fn has_file(&self, file: &str) -> bool {
        self.path(file).exists()
    }

    fn read_json<T: serde::de::DeserializeOwned + Default>(&self, file: &str) -> Result<T> {
        let path = self.path(file);
        if !path.exists() {
            return Ok(T::default());
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("parsing {}", path.display()))
    }

    fn write_json<T: serde::Serialize>(&self, file: &str, value: &T) -> Result<()> {
        let path = self.path(file);
        let tmp_path = path.with_extension("json.tmp");
        let raw = serde_json::to_string_pretty(value)?;
        fs::write(&tmp_path, &raw)
            .with_context(|| format!("writing {}", tmp_path.display()))?;
        if fs::rename(&tmp_path, &path).is_err() {
            fs::write(&path, &raw)
                .with_context(|| format!("finalizing {}", path.display()))?;
            let _ = fs::remove_file(&tmp_path);
        }
        Ok(())
    }

    // ---- Collections (request auth secrets & secret collection variables routed through keychain) ----

    pub fn load_collections(&self) -> Result<Vec<Collection>> {
        let mut collections: Vec<Collection> = self.read_json("collections.json")?;
        for col in &mut collections {
            for var in &mut col.variables {
                if var.is_secret.unwrap_or(false) {
                    if let Ok(real) = secrets::get_secret(&format!("col:{}:{}", col.id, var.key)) {
                        var.value = real;
                    }
                }
            }
            for req in &mut col.requests {
                rehydrate_auth_config(&req.id, &mut req.auth_config);
            }
        }
        Ok(collections)
    }

    pub fn save_collections(&self, collections: &[Collection]) -> Result<()> {
        let mut sanitized = Vec::with_capacity(collections.len());
        for col in collections {
            let mut clean_col = col.clone();
            for var in &mut clean_col.variables {
                if var.is_secret.unwrap_or(false) && !var.value.is_empty() {
                    secrets::set_secret(&format!("col:{}:{}", col.id, var.key), &var.value)
                        .with_context(|| {
                            format!("storing collection secret `{}` in OS keychain", var.key)
                        })?;
                    var.value = String::new();
                }
            }
            for req in &mut clean_col.requests {
                sanitize_auth_config(&req.id, &mut req.auth_config)?;
            }
            sanitized.push(clean_col);
        }
        self.write_json("collections.json", &sanitized)
    }

    pub fn delete_request_secrets(&self, req_id: &str) {
        for name in [
            "token",
            "password",
            "api_key_value",
            "oauth_client_secret",
            "aws_secret_key",
            "aws_session_token",
            "jwt_secret",
        ] {
            let _ = secrets::delete_secret(&format!("req:{req_id}:{name}"));
        }
    }

    pub fn delete_collection_secrets(&self, col: &Collection) {
        for var in &col.variables {
            if var.is_secret.unwrap_or(false) {
                let _ = secrets::delete_secret(&format!("col:{}:{}", col.id, var.key));
            }
        }
        for req in &col.requests {
            self.delete_request_secrets(&req.id);
        }
    }

    pub fn load_history(&self) -> Result<Vec<HistoryItem>> {
        self.read_json("history.json")
    }

    pub fn save_history(&self, history: &[HistoryItem]) -> Result<()> {
        self.write_json("history.json", &history)
    }

    pub fn load_sql_snippets(&self) -> Result<Vec<SqlSnippet>> {
        self.read_json("sql_snippets.json")
    }

    pub fn save_sql_snippets(&self, snippets: &[SqlSnippet]) -> Result<()> {
        self.write_json("sql_snippets.json", &snippets)
    }

    pub fn load_sql_tabs(&self) -> Result<Vec<SqlScriptTab>> {
        self.read_json("sql_tabs.json")
    }

    pub fn save_sql_tabs(&self, tabs: &[SqlScriptTab]) -> Result<()> {
        self.write_json("sql_tabs.json", &tabs)
    }

    pub fn load_ui_prefs(&self) -> Result<UiPrefs> {
        self.read_json("ui_prefs.json")
    }

    pub fn save_ui_prefs(&self, prefs: &UiPrefs) -> Result<()> {
        self.write_json("ui_prefs.json", prefs)
    }

    pub fn load_open_tabs(&self) -> Result<Vec<crate::types::ApiRequest>> {
        let mut tabs: Vec<crate::types::ApiRequest> = self.read_json("open_tabs.json")?;
        for req in &mut tabs {
            rehydrate_auth_config(&req.id, &mut req.auth_config);
        }
        Ok(tabs)
    }

    pub fn save_open_tabs(&self, tabs: &[crate::types::ApiRequest]) -> Result<()> {
        let mut clean = tabs.to_vec();
        for req in &mut clean {
            sanitize_auth_config(&req.id, &mut req.auth_config)?;
        }
        self.write_json("open_tabs.json", &clean)
    }

    pub fn load_ai_api_key(&self, provider_slug: &str) -> Option<String> {
        secrets::get_secret(&format!("ai:{provider_slug}:api_key")).ok()
    }

    pub fn save_ai_api_key(&self, provider_slug: &str, api_key: &str) {
        if api_key.trim().is_empty() {
            let _ = secrets::delete_secret(&format!("ai:{provider_slug}:api_key"));
        } else {
            let _ = secrets::set_secret(&format!("ai:{provider_slug}:api_key"), api_key.trim());
        }
    }

    pub fn delete_global_secret(&self, key: &str) {
        let _ = secrets::delete_secret(&format!("global:{key}"));
    }

    pub fn delete_env_var_secret(&self, env_id: &str, key: &str) {
        let _ = secrets::delete_secret(&format!("env:{env_id}:{key}"));
    }

    pub fn delete_environment_secrets(&self, env: &Environment) {
        for var in &env.variables {
            if var.is_secret.unwrap_or(false) {
                let _ = secrets::delete_secret(&format!("env:{}:{}", env.id, var.key));
            }
        }
    }

    pub fn load_cookies(&self) -> Result<Vec<CookieEntry>> {
        self.read_json("cookies.json")
    }

    pub fn save_cookies(&self, cookies: &[CookieEntry]) -> Result<()> {
        self.write_json("cookies.json", &cookies)
    }

    pub fn load_globals(&self) -> Result<Vec<KeyValuePair>> {
        let mut vars: Vec<KeyValuePair> = self.read_json("globals.json")?;
        for var in &mut vars {
            if var.is_secret.unwrap_or(false) {
                if let Ok(real) = secrets::get_secret(&format!("global:{}", var.key)) {
                    var.value = real;
                }
            }
        }
        Ok(vars)
    }

    pub fn save_globals(&self, globals: &[KeyValuePair]) -> Result<()> {
        let mut clean = globals.to_vec();
        for var in &mut clean {
            if var.is_secret.unwrap_or(false) {
                if var.value.is_empty() {
                    let _ = secrets::delete_secret(&format!("global:{}", var.key));
                } else {
                    secrets::set_secret(&format!("global:{}", var.key), &var.value)
                        .with_context(|| {
                            format!("storing global secret `{}` in OS keychain", var.key)
                        })?;
                    var.value = String::new();
                }
            }
        }
        self.write_json("globals.json", &clean)
    }

    // ---- Database connections (password, SSH, mTLS key, credential URIs routed through keychain) ----

    pub fn load_databases(&self) -> Result<Vec<DatabaseConnection>> {
        let mut dbs: Vec<DatabaseConnection> = self.read_json("databases.json")?;
        for db in &mut dbs {
            db.password = secrets::get_secret(&format!("db:{}:password", db.id)).ok();
            db.ssh_password = secrets::get_secret(&format!("db:{}:ssh_password", db.id)).ok();
            db.ssh_passphrase = secrets::get_secret(&format!("db:{}:ssh_passphrase", db.id)).ok();
            db.ssh_private_key = secrets::get_secret(&format!("db:{}:ssh_private_key", db.id)).ok();
            if db.ssl_client_key.is_none() {
                db.ssl_client_key =
                    secrets::get_secret(&format!("db:{}:ssl_client_key", db.id)).ok();
            }
            if db.connection_string.is_none() {
                db.connection_string =
                    secrets::get_secret(&format!("db:{}:connection_string", db.id)).ok();
            }
        }
        Ok(dbs)
    }

    pub fn save_databases(&self, databases: &[DatabaseConnection]) -> Result<()> {
        let mut sanitized: Vec<DatabaseConnection> = Vec::with_capacity(databases.len());
        for db in databases {
            let mut clean = db.clone();
            if sync_optional_secret(&format!("db:{}:password", db.id), db.password.as_deref())? {
                clean.password = None;
            }
            if sync_optional_secret(
                &format!("db:{}:ssh_password", db.id),
                db.ssh_password.as_deref(),
            )? {
                clean.ssh_password = None;
            }
            if sync_optional_secret(
                &format!("db:{}:ssh_passphrase", db.id),
                db.ssh_passphrase.as_deref(),
            )? {
                clean.ssh_passphrase = None;
            }
            if sync_optional_secret(
                &format!("db:{}:ssh_private_key", db.id),
                db.ssh_private_key.as_deref(),
            )? {
                clean.ssh_private_key = None;
            }
            if sync_optional_secret(
                &format!("db:{}:ssl_client_key", db.id),
                db.ssl_client_key.as_deref(),
            )? {
                clean.ssl_client_key = None;
            }
            if let Some(cs) = db.connection_string.as_deref() {
                if connection_string_has_credentials(cs) {
                    secrets::set_secret(&format!("db:{}:connection_string", db.id), cs)
                        .with_context(|| {
                            format!(
                                "storing credential-bearing connection string for `{}` in OS keychain",
                                db.name
                            )
                        })?;
                    clean.connection_string = None;
                } else {
                    let _ = secrets::delete_secret(&format!("db:{}:connection_string", db.id));
                }
            } else {
                let _ = secrets::delete_secret(&format!("db:{}:connection_string", db.id));
            }
            sanitized.push(clean);
        }
        self.write_json("databases.json", &sanitized)
    }

    pub fn delete_database_secrets(&self, id: &str) -> Result<()> {
        for field in [
            "password",
            "ssh_password",
            "ssh_passphrase",
            "ssh_private_key",
            "ssl_client_key",
            "connection_string",
        ] {
            let _ = secrets::delete_secret(&format!("db:{id}:{field}"));
        }
        Ok(())
    }

    // ---- Environments (only variables flagged isSecret are routed through the keychain) ----

    pub fn load_environments(&self) -> Result<Vec<Environment>> {
        let mut envs: Vec<Environment> = self.read_json("environments.json")?;
        for env in &mut envs {
            for var in &mut env.variables {
                if var.is_secret.unwrap_or(false) {
                    if let Ok(real) = secrets::get_secret(&format!("env:{}:{}", env.id, var.key)) {
                        var.value = real;
                    }
                }
            }
        }
        Ok(envs)
    }

    pub fn save_environments(&self, environments: &[Environment]) -> Result<()> {
        let mut sanitized: Vec<Environment> = Vec::with_capacity(environments.len());
        for env in environments {
            let mut clean = env.clone();
            for var in &mut clean.variables {
                if var.is_secret.unwrap_or(false) {
                    if var.value.is_empty() {
                        let _ = secrets::delete_secret(&format!("env:{}:{}", env.id, var.key));
                    } else {
                        secrets::set_secret(&format!("env:{}:{}", env.id, var.key), &var.value)
                            .with_context(|| {
                                format!(
                                    "storing environment secret `{}` in OS keychain",
                                    var.key
                                )
                            })?;
                        var.value = String::new(); // never written to disk in plaintext
                    }
                }
            }
            sanitized.push(clean);
        }
        self.write_json("environments.json", &sanitized)
    }

    // ---- Trust Layer: Legible Disk Boundary & Live Plaintext-Secret Verification ----

    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }

    pub fn audit_disk_files(&self) -> Vec<DiskFileAudit> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&self.data_dir) else {
            return out;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let (purpose, secret_policy) = match name.as_str() {
                "collections.json" => (
                    "Saved API collections & requests",
                    "Sanitized — auth tokens/secrets stripped to OS keychain",
                ),
                "open_tabs.json" => (
                    "Restored open API request tabs",
                    "Sanitized — auth tokens/secrets stripped to OS keychain",
                ),
                "databases.json" => (
                    "Database connection profiles & cached schema",
                    "Sanitized — passwords, SSH/mTLS keys & credential URIs in OS keychain",
                ),
                "environments.json" => (
                    "Environment variable sets",
                    "Sanitized — variables marked Secret stored in OS keychain",
                ),
                "globals.json" => (
                    "Global workspace variables",
                    "Sanitized — variables marked Secret stored in OS keychain",
                ),
                "cookies.json" => (
                    "RFC 6265 domain-scoped API Cookie Jar",
                    "Local session cookies (clearable anytime)",
                ),
                "history.json" => (
                    "API & SQL execution history log",
                    "Non-secret URLs, timings & SQL text",
                ),
                "sql_tabs.json" | "sql_snippets.json" => (
                    "Saved SQL scratchpads & snippets",
                    "Local SQL text only",
                ),
                "ai_config.json" => (
                    "AI Copilot provider & model preference",
                    "Sanitized — BYOK API key stored in OS keychain",
                ),
                "ui_prefs.json" => ("Theme & layout preferences", "No secrets"),
                "known_hosts" => (
                    "SSH bastion TOFU host-key fingerprints",
                    "Public host keys only",
                ),
                _ => ("Local workspace file", "Local only"),
            };
            out.push(DiskFileAudit {
                filename: name,
                size_bytes: meta.len(),
                purpose,
                secret_policy,
            });
        }
        out.sort_by(|a, b| a.filename.cmp(&b.filename));
        out
    }

    /// Walks all `.json` files inside `data_dir` and verifies that no non-template plaintext
    /// secret fields remain on disk.
    pub fn scan_disk_for_plaintext_secrets(&self) -> DiskSecretScanReport {
        scan_dir_for_plaintext_secrets(&self.data_dir)
    }
}

#[derive(Debug, Clone)]
pub struct DiskFileAudit {
    pub filename: String,
    pub size_bytes: u64,
    pub purpose: &'static str,
    pub secret_policy: &'static str,
}

#[derive(Debug, Clone, Default)]
pub struct DiskSecretScanReport {
    pub files_scanned: usize,
    pub findings: Vec<String>,
}

fn scan_dir_for_plaintext_secrets(dir: &std::path::Path) -> DiskSecretScanReport {
    let mut report = DiskSecretScanReport::default();
    let Ok(entries) = fs::read_dir(dir) else {
        return report;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        report.files_scanned += 1;
        let fname = entry.file_name().to_string_lossy().into_owned();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                scan_json_value(&fname, "", &val, &mut report.findings);
            }
        }
    }
    report
}

fn scan_json_value(
    fname: &str,
    path: &str,
    val: &serde_json::Value,
    findings: &mut Vec<String>,
) {
    const SECRET_KEYS: &[&str] = &[
        "password",
        "sshPassword",
        "sshPrivateKey",
        "sslClientKey",
        "tlsClientKeyPem",
        "token",
        "apiKeyValue",
        "oauthClientSecret",
        "awsSecretKey",
        "awsSessionToken",
        "jwtSecret",
        "apiKey",
    ];
    match val {
        serde_json::Value::Object(map) => {
            if map.get("isSecret").and_then(|v| v.as_bool()) == Some(true) {
                if let Some(v) = map.get("value").and_then(|v| v.as_str()) {
                    if !v.trim().is_empty() && !is_template_placeholder(v) {
                        let k = map.get("key").and_then(|x| x.as_str()).unwrap_or("?");
                        findings.push(format!("{fname}:{path}[key={k}] plaintext isSecret value"));
                    }
                }
            }
            for (k, v) in map {
                let child = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                if SECRET_KEYS.contains(&k.as_str()) {
                    if let Some(s) = v.as_str() {
                        if !s.trim().is_empty() && !is_template_placeholder(s) {
                            findings.push(format!("{fname}:{child} contains plaintext value"));
                        }
                    }
                } else if k == "connectionString" {
                    if let Some(s) = v.as_str() {
                        if connection_string_has_credentials(s) {
                            findings.push(format!(
                                "{fname}:{child} contains credential-bearing connection string"
                            ));
                        }
                    }
                } else {
                    scan_json_value(fname, &child, v, findings);
                }
            }
        }
        serde_json::Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                scan_json_value(fname, &format!("{path}[{i}]"), item, findings);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_template_placeholders_and_credential_connection_strings() {
        assert!(is_template_placeholder("{{API_TOKEN}}"));
        assert!(!is_template_placeholder("sk-live-secret-123"));
        assert!(connection_string_has_credentials(
            "postgres://alice:s3cr3t@db.internal:5432/prod"
        ));
        assert!(connection_string_has_credentials(
            "Server=tcp:localhost,1433;User Id=sa;Password=MyPass123;Encrypt=true"
        ));
        assert!(connection_string_has_credentials(
            "Driver={HDBODBC};ServerNode=host:30015;UID=SYSTEM;PWD=secret;"
        ));
        assert!(!connection_string_has_credentials("http://localhost:8123"));
        assert!(!connection_string_has_credentials("{{DATABASE_URL}}"));
    }

    #[test]
    fn plaintext_secret_disk_scanner_passes_clean_files_and_flags_leaks() {
        let dir = std::env::temp_dir().join(format!("bapu_trust_scan_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        fs::write(
            dir.join("clean.json"),
            r#"{"password": "{{DB_PASS}}", "variables": [{"key": "API_KEY", "value": "", "isSecret": true}]}"#,
        )
        .unwrap();
        let clean_report = scan_dir_for_plaintext_secrets(&dir);
        assert_eq!(clean_report.files_scanned, 1);
        assert!(clean_report.findings.is_empty(), "{:?}", clean_report.findings);

        fs::write(
            dir.join("leak.json"),
            r#"{"password": "raw_plaintext_password", "connectionString": "postgres://u:p@host/db"}"#,
        )
        .unwrap();
        let leak_report = scan_dir_for_plaintext_secrets(&dir);
        assert_eq!(leak_report.files_scanned, 2);
        assert_eq!(leak_report.findings.len(), 2, "{:?}", leak_report.findings);

        let _ = fs::remove_dir_all(&dir);
    }
}
