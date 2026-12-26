//! High-impact developer ergonomics engines powering Bapu Studio v2.1+:
//! - **JSONPath & Response Extractor** (`extract_response_value`, `apply_response_extractors`)
//! - **Declarative No-Code Assertions** (`evaluate_assertions` — Bruno/Hoppscotch style)
//! - **Line-by-Line Response Diff** (`diff_lines`)
//! - **`.env` File Parser & Exporter** (`parse_dotenv`, `format_dotenv`)
//! - **SQL Production Safety Guard** (`inspect_sql_safety` — TablePlus/DataGrip Safe Mode)
//! - **Schema-Aware SQL Autocomplete** (`suggest_sql_completions` — tables, columns, aliases, FK JOINs)
//! - **Database Schema → REST API Collection & Mock Generator** (`generate_api_collection_from_schema`)
//! - **JUnit XML CI Test Reporter** (`format_runner_junit_xml` — for `bapu-cli`)

use crate::db_sql_tools::split_sql_statements;
use crate::runner::CollectionRunReport;
use crate::types::{
    ApiAssertion, ApiExample, ApiRequest, ApiResponse, AssertionOp, AuthConfig, AuthType,
    BodyType, Collection, ColumnDefinition, HttpMethod, KeyValuePair, ResponseExtractor,
    TableSchema, TestAssertionResult,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

// ============================================================================
// 1. JSONPath & Response Value Extraction (Declarative Assertions + Chaining)
// ============================================================================

/// Extracts a value from `response` using intuitive expressions:
/// - `status` / `code` -> HTTP status number
/// - `timeMs` / `responseTime` -> elapsed ms
/// - `sizeBytes` -> response size in bytes
/// - `header.<name>` (case-insensitive) -> header string
/// - `cookie.<name>` -> cookie string
/// - `$.path.to[0].field` or `$.items.length` -> JSONPath into `response.data`
/// - `body` -> full body string/JSON
pub fn extract_response_value(resp: &ApiResponse, expr: &str) -> Option<Value> {
    let e = expr.trim();
    if e.is_empty() {
        return None;
    }
    if e.eq_ignore_ascii_case("status") || e.eq_ignore_ascii_case("code") {
        return Some(json!(resp.status));
    }
    if e.eq_ignore_ascii_case("timeMs") || e.eq_ignore_ascii_case("responseTime") {
        return Some(json!(resp.time_ms));
    }
    if e.eq_ignore_ascii_case("sizeBytes") {
        return Some(json!(resp.size_bytes));
    }
    if e.eq_ignore_ascii_case("body") {
        return Some(resp.data.clone());
    }
    if let Some(hdr) = e
        .strip_prefix("header.")
        .or_else(|| e.strip_prefix("headers."))
    {
        let target = hdr.trim().to_ascii_lowercase();
        return resp
            .headers
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == target)
            .map(|(_, v)| Value::String(v.clone()));
    }
    if let Some(ck) = e
        .strip_prefix("cookie.")
        .or_else(|| e.strip_prefix("cookies."))
    {
        let target = ck.trim();
        return resp
            .cookies
            .iter()
            .find(|c| c.name == target)
            .map(|c| Value::String(c.value.clone()));
    }
    if e == "$" || e.starts_with("$.") || e.starts_with("$[") {
        return extract_jsonpath(&resp.data, e);
    }
    // Convenience fallback: allow bare dotted path into JSON body (e.g. `data.user.id`)
    extract_jsonpath(&resp.data, &format!("$.{e}"))
}

/// Evaluates a lightweight JSONPath subset (`$.a.b[0].c`, `$['x-id']`, `.length`) on a JSON value.
pub fn extract_jsonpath(root: &Value, path: &str) -> Option<Value> {
    let p = path.trim();
    if p == "$" {
        return Some(root.clone());
    }
    let rest = p.strip_prefix('$')?;
    let mut current = root;
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '.' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                    i += 1;
                }
                let seg: String = chars[start..i].iter().collect();
                if seg.is_empty() {
                    continue;
                }
                if seg == "length" {
                    if let Some(arr) = current.as_array() {
                        return if i == chars.len() {
                            Some(json!(arr.len()))
                        } else {
                            None
                        };
                    }
                    if let Some(s) = current.as_str() {
                        if i == chars.len() {
                            return Some(json!(s.chars().count()));
                        }
                    }
                    if let Some(obj) = current.as_object() {
                        if !obj.contains_key("length") && i == chars.len() {
                            return Some(json!(obj.len()));
                        }
                    }
                }
                current = current.get(&seg)?;
            }
            '[' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                if i >= chars.len() {
                    return None;
                }
                let inner: String = chars[start..i].iter().collect();
                i += 1; // skip ']'
                let trimmed = inner.trim();
                if (trimmed.starts_with('\'') && trimmed.ends_with('\''))
                    || (trimmed.starts_with('"') && trimmed.ends_with('"'))
                {
                    let key = &trimmed[1..trimmed.len().saturating_sub(1)];
                    current = current.get(key)?;
                } else if let Ok(idx) = trimmed.parse::<usize>() {
                    current = current.as_array()?.get(idx)?;
                } else {
                    current = current.get(trimmed)?;
                }
            }
            _ => return None,
        }
    }

    Some(current.clone())
}

fn value_to_plain_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

/// Evaluates declarative no-code assertions against `response`.
pub fn evaluate_assertions(
    assertions: &[ApiAssertion],
    resp: &ApiResponse,
) -> Vec<TestAssertionResult> {
    let mut out = Vec::new();
    for a in assertions.iter().filter(|a| a.enabled && !a.source.trim().is_empty()) {
        let actual_opt = extract_response_value(resp, &a.source);
        let label = format!("{} {} {}", a.source.trim(), a.op.label(), a.expected.trim())
            .trim()
            .to_string();

        let (passed, err) = match a.op {
            AssertionOp::Exists => match actual_opt {
                Some(ref v) if !v.is_null() => (true, None),
                _ => (false, Some(format!("Expected `{}` to exist and be non-null", a.source))),
            },
            AssertionOp::NotExists => match actual_opt {
                None | Some(Value::Null) => (true, None),
                Some(v) => (false, Some(format!("Expected `{}` not to exist, got {v}", a.source))),
            },
            AssertionOp::Eq => match actual_opt {
                Some(v) => {
                    let s = value_to_plain_string(&v);
                    if s == a.expected.trim() {
                        (true, None)
                    } else {
                        (false, Some(format!("Expected `{}` == `{}`, got `{s}`", a.source, a.expected.trim())))
                    }
                }
                None => (false, Some(format!("Path `{}` not found in response", a.source))),
            },
            AssertionOp::Neq => match actual_opt {
                Some(v) => {
                    let s = value_to_plain_string(&v);
                    if s != a.expected.trim() {
                        (true, None)
                    } else {
                        (false, Some(format!("Expected `{}` != `{}`", a.source, a.expected.trim())))
                    }
                }
                None => (true, None),
            },
            AssertionOp::Contains => match actual_opt {
                Some(v) => {
                    let s = value_to_plain_string(&v);
                    if s.contains(a.expected.trim()) {
                        (true, None)
                    } else {
                        (false, Some(format!("Expected `{s}` to contain `{}`", a.expected.trim())))
                    }
                }
                None => (false, Some(format!("Path `{}` not found in response", a.source))),
            },
            AssertionOp::NotContains => match actual_opt {
                Some(v) => {
                    let s = value_to_plain_string(&v);
                    if !s.contains(a.expected.trim()) {
                        (true, None)
                    } else {
                        (false, Some(format!("Expected `{s}` not to contain `{}`", a.expected.trim())))
                    }
                }
                None => (true, None),
            },
            AssertionOp::Lt | AssertionOp::Lte | AssertionOp::Gt | AssertionOp::Gte => {
                let Some(actual_v) = actual_opt else {
                    out.push(TestAssertionResult {
                        name: label,
                        passed: false,
                        error: Some(format!("Path `{}` not found in response", a.source)),
                    });
                    continue;
                };
                let actual_num = actual_v
                    .as_f64()
                    .or_else(|| actual_v.as_str().and_then(|s| s.parse::<f64>().ok()));
                let exp_num = a.expected.trim().parse::<f64>().ok();
                match (actual_num, exp_num) {
                    (Some(av), Some(ev)) => {
                        let ok = match a.op {
                            AssertionOp::Lt => av < ev,
                            AssertionOp::Lte => av <= ev,
                            AssertionOp::Gt => av > ev,
                            AssertionOp::Gte => av >= ev,
                            _ => false,
                        };
                        if ok {
                            (true, None)
                        } else {
                            (false, Some(format!("Expected {av} {} {ev}", a.op.label())))
                        }
                    }
                    _ => (
                        false,
                        Some(format!(
                            "Numeric comparison failed for `{}` vs `{}`",
                            actual_v,
                            a.expected.trim()
                        )),
                    ),
                }
            }
            AssertionOp::IsNumber => match actual_opt {
                Some(Value::Number(_)) => (true, None),
                other => (false, Some(format!("Expected number, got {other:?}"))),
            },
            AssertionOp::IsString => match actual_opt {
                Some(Value::String(_)) => (true, None),
                other => (false, Some(format!("Expected string, got {other:?}"))),
            },
            AssertionOp::IsArray => match actual_opt {
                Some(Value::Array(_)) => (true, None),
                other => (false, Some(format!("Expected array, got {other:?}"))),
            },
            AssertionOp::IsObject => match actual_opt {
                Some(Value::Object(_)) => (true, None),
                other => (false, Some(format!("Expected object, got {other:?}"))),
            },
        };

        out.push(TestAssertionResult {
            name: label,
            passed,
            error: err,
        });
    }
    out
}

/// Runs declarative response extractors (`$.access_token -> AUTH_TOKEN`) to chain responses into
/// environment variables without writing JavaScript.
pub fn apply_response_extractors(
    extractors: &[ResponseExtractor],
    resp: &ApiResponse,
) -> HashMap<String, String> {
    let mut extracted = HashMap::new();
    for ex in extractors
        .iter()
        .filter(|e| e.enabled && !e.source.trim().is_empty() && !e.target_var.trim().is_empty())
    {
        if let Some(val) = extract_response_value(resp, &ex.source) {
            if !val.is_null() {
                extracted.insert(ex.target_var.trim().to_string(), value_to_plain_string(&val));
            }
        }
    }
    extracted
}

// ============================================================================
// 2. Unified Line-by-Line Response Diff (Baseline / Example Comparison)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLineKind {
    Equal,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

/// Computes a clean line-by-line LCS diff between `left` (baseline) and `right` (current).
/// Caps DP table size for very large payloads (>600 lines) with a fast fallback so UI stays 60fps.
pub fn diff_lines(left: &str, right: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = left.lines().collect();
    let b: Vec<&str> = right.lines().collect();

    if a.len() * b.len() > 360_000 {
        let mut out = Vec::with_capacity(a.len() + b.len());
        let max_len = a.len().max(b.len());
        for i in 0..max_len {
            match (a.get(i), b.get(i)) {
                (Some(la), Some(lb)) if la == lb => out.push(DiffLine {
                    kind: DiffLineKind::Equal,
                    text: (*la).to_string(),
                }),
                (Some(la), Some(lb)) => {
                    out.push(DiffLine {
                        kind: DiffLineKind::Removed,
                        text: (*la).to_string(),
                    });
                    out.push(DiffLine {
                        kind: DiffLineKind::Added,
                        text: (*lb).to_string(),
                    });
                }
                (Some(la), None) => out.push(DiffLine {
                    kind: DiffLineKind::Removed,
                    text: (*la).to_string(),
                }),
                (None, Some(lb)) => out.push(DiffLine {
                    kind: DiffLineKind::Added,
                    text: (*lb).to_string(),
                }),
                (None, None) => {}
            }
        }
        return out;
    }

    let n = a.len();
    let m = b.len();
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(DiffLine {
                kind: DiffLineKind::Equal,
                text: a[i].to_string(),
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine {
                kind: DiffLineKind::Removed,
                text: a[i].to_string(),
            });
            i += 1;
        } else {
            out.push(DiffLine {
                kind: DiffLineKind::Added,
                text: b[j].to_string(),
            });
            j += 1;
        }
    }
    while i < n {
        out.push(DiffLine {
            kind: DiffLineKind::Removed,
            text: a[i].to_string(),
        });
        i += 1;
    }
    while j < m {
        out.push(DiffLine {
            kind: DiffLineKind::Added,
            text: b[j].to_string(),
        });
        j += 1;
    }
    out
}

// ============================================================================
// 3. `.env` File Parser & Exporter (Secrets Matrix)
// ============================================================================

/// Returns true if a variable name looks secret-bearing and should default to OS keychain storage.
pub fn looks_like_secret_key(key: &str) -> bool {
    let u = key.to_ascii_uppercase();
    [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "PWD",
        "API_KEY",
        "APIKEY",
        "PRIVATE_KEY",
        "ACCESS_KEY",
        "AUTH",
        "CREDENTIAL",
        "DSN",
        "DATABASE_URL",
        "JWT",
    ]
    .iter()
    .any(|kw| u.contains(kw))
}

/// Parses a standard `.env` file (supporting `export KEY=val`, `#` comments, single/double quotes,
/// and `\n`/`\t` escapes) into `KeyValuePair` entries.
pub fn parse_dotenv(raw: &str) -> Vec<KeyValuePair> {
    let mut vars = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let body = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        let Some((k, v_raw)) = body.split_once('=') else {
            continue;
        };
        let key = k.trim().to_string();
        if key.is_empty() {
            continue;
        }
        let v_trim = v_raw.trim();
        let value = if v_trim.starts_with('"') && v_trim.len() >= 2 && v_trim.ends_with('"') {
            v_trim[1..v_trim.len() - 1]
                .replace("\\n", "\n")
                .replace("\\r", "\r")
                .replace("\\t", "\t")
                .replace("\\\"", "\"")
        } else if v_trim.starts_with('\'') && v_trim.len() >= 2 && v_trim.ends_with('\'') {
            v_trim[1..v_trim.len() - 1].to_string()
        } else {
            // Strip inline `# comment` only when preceded by whitespace
            match v_trim.find(" #") {
                Some(pos) => v_trim[..pos].trim_end().to_string(),
                None => v_trim.to_string(),
            }
        };

        vars.push(KeyValuePair {
            id: uuid::Uuid::new_v4().to_string(),
            is_secret: Some(looks_like_secret_key(&key)),
            key,
            value,
            enabled: true,
        });
    }
    vars
}

/// Formats variables into a clean `.env` file string, optionally masking secret values for sharing.
pub fn format_dotenv(vars: &[KeyValuePair], redact_secrets: bool) -> String {
    let mut out = String::new();
    for v in vars.iter().filter(|v| v.enabled && !v.key.trim().is_empty()) {
        let val = if redact_secrets && v.is_secret.unwrap_or(false) {
            "CHANGE_ME".to_string()
        } else if v.value.contains([' ', '#', '\n', '"', '=']) {
            format!(
                "\"{}\"",
                v.value
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n")
            )
        } else {
            v.value.clone()
        };
        out.push_str(&format!("{}={val}\n", v.key.trim()));
    }
    out
}

// ============================================================================
// 4. SQL Production Safety Guard (Read-Only Mode + Destructive Query Detector)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlRiskKind {
    ReadOnlyBlocked,
    DestructiveDdl,
    UnfilteredUpdateOrDelete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSafetyWarning {
    pub kind: SqlRiskKind,
    pub summary: String,
    pub statement_preview: String,
}

fn strip_leading_sql_comments(sql: &str) -> &str {
    let mut rest = sql.trim_start();
    loop {
        if let Some(after) = rest.strip_prefix("--") {
            rest = after
                .find('\n')
                .map(|i| &after[i + 1..])
                .unwrap_or("")
                .trim_start();
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after
                .find("*/")
                .map(|i| &after[i + 2..])
                .unwrap_or("")
                .trim_start();
        } else {
            break;
        }
    }
    rest
}

fn is_readonly_sql_statement(upper_normalized: &str) -> bool {
    let first = upper_normalized.split_whitespace().next().unwrap_or("");
    matches!(
        first,
        "SELECT"
            | "WITH"
            | "SHOW"
            | "EXPLAIN"
            | "DESCRIBE"
            | "DESC"
            | "PRAGMA"
            | "VALUES"
            | "TABLE"
            | "HELP"
            | "RETURN"
            | "MATCH"
    ) && !upper_normalized.contains(" INSERT ")
        && !upper_normalized.contains(" UPDATE ")
        && !upper_normalized.contains(" DELETE ")
        && !upper_normalized.contains(" DROP ")
        && !upper_normalized.contains(" TRUNCATE ")
}

/// Inspects a SQL query or multi-statement script for Read-Only violations or destructive
/// statements (`DROP`, `TRUNCATE`, `ALTER ... DROP`, `DELETE`/`UPDATE` without `WHERE`).
pub fn inspect_sql_safety(
    sql: &str,
    read_only: bool,
    safe_mode: bool,
) -> Option<SqlSafetyWarning> {
    if !read_only && !safe_mode {
        return None;
    }

    for stmt in split_sql_statements(sql) {
        let cleaned = strip_leading_sql_comments(&stmt);
        if cleaned.is_empty() {
            continue;
        }
        let normalized: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        let upper = normalized.to_ascii_uppercase();
        let preview: String = normalized.chars().take(120).collect();
        let first = upper.split_whitespace().next().unwrap_or("");

        if read_only && !is_readonly_sql_statement(&upper) {
            return Some(SqlSafetyWarning {
                kind: SqlRiskKind::ReadOnlyBlocked,
                summary: format!(
                    "Connection is in Read-Only mode — `{first}` statements are blocked."
                ),
                statement_preview: preview,
            });
        }

        if safe_mode {
            if matches!(first, "DROP" | "TRUNCATE") {
                return Some(SqlSafetyWarning {
                    kind: SqlRiskKind::DestructiveDdl,
                    summary: format!(
                        "Destructive `{first}` statement detected. Confirm before executing."
                    ),
                    statement_preview: preview,
                });
            }
            if first == "ALTER" && upper.contains(" DROP ") {
                return Some(SqlSafetyWarning {
                    kind: SqlRiskKind::DestructiveDdl,
                    summary: "Destructive `ALTER ... DROP` statement detected. Confirm before executing.".into(),
                    statement_preview: preview,
                });
            }
            if matches!(first, "DELETE" | "UPDATE") && !upper.contains(" WHERE ") {
                return Some(SqlSafetyWarning {
                    kind: SqlRiskKind::UnfilteredUpdateOrDelete,
                    summary: format!(
                        "`{first}` statement has NO `WHERE` clause and will modify every row in the table!"
                    ),
                    statement_preview: preview,
                });
            }
        }
    }
    None
}

// ============================================================================
// 5. Schema-Aware SQL Autocomplete (Tables, Columns, Aliases & FK JOINs)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlCompletion {
    pub label: String,
    pub insert_text: String,
    pub detail: String,
    pub kind: &'static str, // "TABLE" | "COL" | "JOIN" | "KW"
}

const SQL_KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "JOIN", "LEFT JOIN", "INNER JOIN", "ON", "GROUP BY", "ORDER BY",
    "HAVING", "LIMIT", "OFFSET", "INSERT INTO", "VALUES", "UPDATE", "SET", "DELETE FROM",
    "DISTINCT", "COUNT(*)", "AS", "AND", "OR", "IN", "IS NULL", "IS NOT NULL", "BETWEEN", "LIKE",
    "CASE WHEN", "COALESCE", "RETURNING",
];

/// Suggests context-aware SQL completions from the loaded `TableSchema`s for the current SQL buffer:
/// - `alias.` or `table.` -> columns belonging to that table/alias
/// - After `JOIN ` -> smart FK-based `table ON ...` join suggestions + all table names
/// - After `FROM ` / `INTO ` / `UPDATE ` -> table names
/// - Otherwise -> matching columns of referenced tables, table names, and SQL keywords
pub fn suggest_sql_completions(sql: &str, tables: &[TableSchema], max_items: usize) -> Vec<SqlCompletion> {
    if tables.is_empty() && sql.trim().is_empty() {
        return vec![];
    }

    // Extract referenced tables and aliases (`FROM users u`, `JOIN orders AS o`)
    let mut alias_to_table: HashMap<String, &TableSchema> = HashMap::new();
    let mut referenced_tables: Vec<&TableSchema> = Vec::new();
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';'))
        .filter(|t| !t.is_empty())
        .collect();

    for idx in 0..tokens.len() {
        let up = tokens[idx].to_ascii_uppercase();
        if matches!(up.as_str(), "FROM" | "JOIN" | "UPDATE" | "INTO") {
            if let Some(raw_tbl) = tokens.get(idx + 1) {
                let clean_tbl = raw_tbl.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']'));
                if let Some(schema) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(clean_tbl)) {
                    referenced_tables.push(schema);
                    alias_to_table.insert(schema.name.to_ascii_lowercase(), schema);
                    // Check for optional alias (`AS alias` or bare `alias`)
                    if let Some(next_tok) = tokens.get(idx + 2) {
                        let next_up = next_tok.to_ascii_uppercase();
                        if next_up == "AS" {
                            if let Some(al) = tokens.get(idx + 3) {
                                alias_to_table.insert(al.to_ascii_lowercase(), schema);
                            }
                        } else if !SQL_KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(&next_up))
                            && !matches!(next_up.as_str(), "ON" | "WHERE" | "SET" | "LEFT" | "RIGHT" | "INNER" | "OUTER")
                        {
                            alias_to_table.insert(next_tok.to_ascii_lowercase(), schema);
                        }
                    }
                }
            }
        }
    }

    // Inspect trailing word being typed
    let trailing = sql
        .rsplit(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';' | '='))
        .next()
        .unwrap_or("");
    let prev_word = sql
        .trim_end_matches(|c: char| !c.is_whitespace())
        .split_whitespace()
        .last()
        .unwrap_or("")
        .to_ascii_uppercase();

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // Case 1: `table_or_alias.prefix` -> column completions for that table
    if let Some((qualifier, col_prefix)) = trailing.rsplit_once('.') {
        let q_clean = qualifier
            .trim_matches(|c| matches!(c, '"' | '`' | '[' | ']'))
            .to_ascii_lowercase();
        let pref = col_prefix.to_ascii_lowercase();
        if let Some(schema) = alias_to_table
            .get(&q_clean)
            .copied()
            .or_else(|| tables.iter().find(|t| t.name.eq_ignore_ascii_case(&q_clean)))
        {
            for col in &schema.columns {
                if pref.is_empty() || col.name.to_ascii_lowercase().starts_with(&pref) {
                    let key = format!("col:{}", col.name);
                    if seen.insert(key) {
                        out.push(SqlCompletion {
                            label: col.name.clone(),
                            insert_text: col.name.clone(),
                            detail: format!("{}.{} ({})", schema.name, col.name, col.col_type),
                            kind: "COL",
                        });
                    }
                }
            }
            out.truncate(max_items);
            return out;
        }
    }

    let pref = trailing.to_ascii_lowercase();

    // Case 2: Smart FK JOIN suggestions right after `JOIN`
    if prev_word == "JOIN" {
        for ref_tbl in &referenced_tables {
            // Outgoing FKs from already-referenced tables
            for fk in &ref_tbl.foreign_keys {
                if pref.is_empty() || fk.referenced_table.to_ascii_lowercase().starts_with(&pref) {
                    let join_clause = format!(
                        "{} ON {}.{} = {}.{}",
                        fk.referenced_table, ref_tbl.name, fk.column, fk.referenced_table, fk.referenced_column
                    );
                    if seen.insert(join_clause.clone()) {
                        out.push(SqlCompletion {
                            label: format!("JOIN {}", fk.referenced_table),
                            insert_text: join_clause,
                            detail: format!("FK {}.{} -> {}.{}", ref_tbl.name, fk.column, fk.referenced_table, fk.referenced_column),
                            kind: "JOIN",
                        });
                    }
                }
            }
            // Incoming FKs from other tables pointing to `ref_tbl`
            for other in tables {
                for fk in &other.foreign_keys {
                    if fk.referenced_table.eq_ignore_ascii_case(&ref_tbl.name)
                        && (pref.is_empty() || other.name.to_ascii_lowercase().starts_with(&pref))
                    {
                        let join_clause = format!(
                            "{} ON {}.{} = {}.{}",
                            other.name, other.name, fk.column, ref_tbl.name, fk.referenced_column
                        );
                        if seen.insert(join_clause.clone()) {
                            out.push(SqlCompletion {
                                label: format!("JOIN {}", other.name),
                                insert_text: join_clause,
                                detail: format!("FK {}.{} -> {}.{}", other.name, fk.column, ref_tbl.name, fk.referenced_column),
                                kind: "JOIN",
                            });
                        }
                    }
                }
            }
        }
    }

    // Case 3: Table-expecting clauses (`FROM`, `JOIN`, `UPDATE`, `INTO`)
    if matches!(prev_word.as_str(), "FROM" | "JOIN" | "UPDATE" | "INTO") {
        for t in tables {
            if (pref.is_empty() || t.name.to_ascii_lowercase().contains(&pref))
                && seen.insert(format!("tbl:{}", t.name))
            {
                out.push(SqlCompletion {
                    label: t.name.clone(),
                    insert_text: t.name.clone(),
                    detail: format!("{} ({} cols)", t.object_type, t.columns.len()),
                    kind: "TABLE",
                });
            }
        }
        out.truncate(max_items);
        return out;
    }

    // Case 4: General completion — columns from referenced tables first, then tables, then SQL keywords
    if !pref.is_empty() {
        for t in &referenced_tables {
            for col in &t.columns {
                if col.name.to_ascii_lowercase().starts_with(&pref) && seen.insert(format!("col:{}", col.name)) {
                    out.push(SqlCompletion {
                        label: col.name.clone(),
                        insert_text: col.name.clone(),
                        detail: format!("{}.{} ({})", t.name, col.name, col.col_type),
                        kind: "COL",
                    });
                }
            }
        }
        for t in tables {
            if t.name.to_ascii_lowercase().starts_with(&pref) && seen.insert(format!("tbl:{}", t.name)) {
                out.push(SqlCompletion {
                    label: t.name.clone(),
                    insert_text: t.name.clone(),
                    detail: format!("{} ({} cols)", t.object_type, t.columns.len()),
                    kind: "TABLE",
                });
            }
        }
        for &kw in SQL_KEYWORDS {
            if kw.to_ascii_lowercase().starts_with(&pref) && seen.insert(format!("kw:{kw}")) {
                out.push(SqlCompletion {
                    label: kw.to_string(),
                    insert_text: kw.to_string(),
                    detail: "SQL keyword".into(),
                    kind: "KW",
                });
            }
        }
    }

    out.truncate(max_items);
    out
}

// ============================================================================
// 6. Database Schema -> REST API Collection & Mock Server Generator
// ============================================================================

fn sample_json_for_column(col: &ColumnDefinition) -> Value {
    let u = col.col_type.to_ascii_uppercase();
    let name_l = col.name.to_ascii_lowercase();
    if name_l.contains("email") {
        return json!("ada@example.com");
    }
    if name_l.contains("name") {
        return json!("Ada Lovelace");
    }
    if name_l.contains("status") {
        return json!("active");
    }
    if u.contains("BOOL") {
        return json!(true);
    }
    if u.contains("INT") || u.contains("SERIAL") {
        return json!(1);
    }
    if u.contains("DEC") || u.contains("NUM") || u.contains("FLOAT") || u.contains("DOUBLE") || u.contains("REAL") {
        return json!(49.99);
    }
    if u.contains("TIME") || u.contains("DATE") {
        return json!("2026-12-26T00:00:00Z");
    }
    if u.contains("JSON") {
        return json!({});
    }
    json!(format!("sample_{}", col.name))
}

/// Synthesizes a ready-to-test CRUD REST API `Collection` (complete with realistic JSON bodies,
/// declarative status assertions, and saved `ApiExample` responses for the built-in Mock Server)
/// directly from an introspected database schema!
pub fn generate_api_collection_from_schema(
    db_name: &str,
    tables: &[TableSchema],
    base_url_placeholder: &str,
) -> Collection {
    let col_id = uuid::Uuid::new_v4().to_string();
    let base = base_url_placeholder.trim_end_matches('/');
    let mut requests = Vec::new();

    for tbl in tables.iter().filter(|t| t.object_type == "TABLE").take(25) {
        let pk = tbl
            .columns
            .iter()
            .find(|c| c.is_primary_key)
            .map(|c| c.name.as_str())
            .unwrap_or("id");

        let mut sample_obj = serde_json::Map::new();
        let mut create_obj = serde_json::Map::new();
        for col in &tbl.columns {
            let v = sample_json_for_column(col);
            sample_obj.insert(col.name.clone(), v.clone());
            if !col.auto_increment {
                create_obj.insert(col.name.clone(), v);
            }
        }
        let sample_item_json = serde_json::to_string_pretty(&Value::Object(sample_obj.clone()))
            .unwrap_or_else(|_| "{}".into());
        let sample_list_json =
            serde_json::to_string_pretty(&json!([Value::Object(sample_obj)])).unwrap_or_else(|_| "[]".into());
        let create_body_json =
            serde_json::to_string_pretty(&Value::Object(create_obj)).unwrap_or_else(|_| "{}".into());

        let status_assert = |code: u16| ApiAssertion {
            id: uuid::Uuid::new_v4().to_string(),
            source: "status".into(),
            op: AssertionOp::Eq,
            expected: code.to_string(),
            enabled: true,
        };

        // 1. GET /<table> (List)
        requests.push(ApiRequest {
            id: uuid::Uuid::new_v4().to_string(),
            name: format!("List {}", tbl.name),
            method: HttpMethod::GET,
            url: format!("{base}/{}", tbl.name),
            description: Some(format!("Auto-generated from `{db_name}.{}`", tbl.name)),
            collection_id: Some(col_id.clone()),
            assertions: vec![status_assert(200)],
            examples: vec![ApiExample {
                id: uuid::Uuid::new_v4().to_string(),
                name: "200 OK".into(),
                status: 200,
                headers: HashMap::from([("content-type".into(), "application/json".into())]),
                body: sample_list_json,
            }],
            ..Default::default()
        });

        // 2. GET /<table>/:<pk> (Get by PK)
        requests.push(ApiRequest {
            id: uuid::Uuid::new_v4().to_string(),
            name: format!("Get {} by {pk}", tbl.name),
            method: HttpMethod::GET,
            url: format!("{base}/{}/:{pk}", tbl.name),
            path_params: vec![KeyValuePair {
                id: uuid::Uuid::new_v4().to_string(),
                key: pk.to_string(),
                value: "1".into(),
                enabled: true,
                is_secret: None,
            }],
            collection_id: Some(col_id.clone()),
            assertions: vec![status_assert(200)],
            examples: vec![ApiExample {
                id: uuid::Uuid::new_v4().to_string(),
                name: "200 OK".into(),
                status: 200,
                headers: HashMap::from([("content-type".into(), "application/json".into())]),
                body: sample_item_json.clone(),
            }],
            ..Default::default()
        });

        // 3. POST /<table> (Create)
        requests.push(ApiRequest {
            id: uuid::Uuid::new_v4().to_string(),
            name: format!("Create {}", tbl.name),
            method: HttpMethod::POST,
            url: format!("{base}/{}", tbl.name),
            body_type: BodyType::Json,
            body_content: create_body_json.clone(),
            auth_type: AuthType::None,
            auth_config: AuthConfig::default(),
            collection_id: Some(col_id.clone()),
            assertions: vec![status_assert(201)],
            examples: vec![ApiExample {
                id: uuid::Uuid::new_v4().to_string(),
                name: "201 Created".into(),
                status: 201,
                headers: HashMap::from([("content-type".into(), "application/json".into())]),
                body: sample_item_json.clone(),
            }],
            ..Default::default()
        });

        // 4. PATCH /<table>/:<pk> (Update)
        requests.push(ApiRequest {
            id: uuid::Uuid::new_v4().to_string(),
            name: format!("Update {}", tbl.name),
            method: HttpMethod::PATCH,
            url: format!("{base}/{}/:{pk}", tbl.name),
            path_params: vec![KeyValuePair {
                id: uuid::Uuid::new_v4().to_string(),
                key: pk.to_string(),
                value: "1".into(),
                enabled: true,
                is_secret: None,
            }],
            body_type: BodyType::Json,
            body_content: create_body_json,
            collection_id: Some(col_id.clone()),
            assertions: vec![status_assert(200)],
            examples: vec![ApiExample {
                id: uuid::Uuid::new_v4().to_string(),
                name: "200 OK".into(),
                status: 200,
                headers: HashMap::from([("content-type".into(), "application/json".into())]),
                body: sample_item_json,
            }],
            ..Default::default()
        });

        // 5. DELETE /<table>/:<pk> (Delete)
        requests.push(ApiRequest {
            id: uuid::Uuid::new_v4().to_string(),
            name: format!("Delete {}", tbl.name),
            method: HttpMethod::DELETE,
            url: format!("{base}/{}/:{pk}", tbl.name),
            path_params: vec![KeyValuePair {
                id: uuid::Uuid::new_v4().to_string(),
                key: pk.to_string(),
                value: "1".into(),
                enabled: true,
                is_secret: None,
            }],
            collection_id: Some(col_id.clone()),
            assertions: vec![status_assert(204)],
            examples: vec![ApiExample {
                id: uuid::Uuid::new_v4().to_string(),
                name: "204 No Content".into(),
                status: 204,
                headers: HashMap::new(),
                body: String::new(),
            }],
            ..Default::default()
        });
    }

    Collection {
        id: col_id,
        name: format!("{db_name} CRUD API"),
        description: Some(format!(
            "Auto-generated REST CRUD collection & mock examples from database `{db_name}`."
        )),
        requests,
        variables: vec![KeyValuePair {
            id: uuid::Uuid::new_v4().to_string(),
            key: "BASE_URL".into(),
            value: "http://127.0.0.1:4010".into(),
            enabled: true,
            is_secret: Some(false),
        }],
        folder_path: None,
    }
}

// ============================================================================
// 7. JUnit XML Report Formatter (for Headless `bapu-cli` CI/CD Pipelines)
// ============================================================================

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Renders a `CollectionRunReport` into standard JUnit XML suitable for GitHub Actions,
/// GitLab CI, Jenkins, and CircleCI test reporters.
pub fn format_runner_junit_xml(report: &CollectionRunReport) -> String {
    let total_cases: usize = report
        .steps
        .iter()
        .map(|s| s.assertions.len().max(1))
        .sum();
    let total_failures = report.failed_assertions + report.failed_requests;
    let total_secs: f64 = report.steps.iter().map(|s| s.time_ms as f64 / 1000.0).sum();

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<testsuites name=\"Bapu Studio\" tests=\"{total_cases}\" failures=\"{total_failures}\" time=\"{total_secs:.3}\">\n"
    ));
    xml.push_str(&format!(
        "  <testsuite name=\"{}\" tests=\"{total_cases}\" failures=\"{total_failures}\" time=\"{total_secs:.3}\">\n",
        xml_escape(&report.collection_name)
    ));

    for step in &report.steps {
        let classname = format!(
            "iter{}.{} {}",
            step.iteration,
            step.method.as_str(),
            step.request_name
        );
        let time_s = step.time_ms as f64 / 1000.0;
        if let Some(ref err) = step.error {
            xml.push_str(&format!(
                "    <testcase classname=\"{}\" name=\"HTTP Request\" time=\"{time_s:.3}\">\n",
                xml_escape(&classname)
            ));
            xml.push_str(&format!(
                "      <failure message=\"{}\">{}</failure>\n",
                xml_escape(err),
                xml_escape(&format!("{} {}", step.method.as_str(), step.url))
            ));
            xml.push_str("    </testcase>\n");
            continue;
        }
        if step.assertions.is_empty() {
            xml.push_str(&format!(
                "    <testcase classname=\"{}\" name=\"HTTP {}\" time=\"{time_s:.3}\" />\n",
                xml_escape(&classname),
                step.status.unwrap_or(0)
            ));
        } else {
            for a in &step.assertions {
                xml.push_str(&format!(
                    "    <testcase classname=\"{}\" name=\"{}\" time=\"{time_s:.3}\"",
                    xml_escape(&classname),
                    xml_escape(&a.name)
                ));
                if a.passed {
                    xml.push_str(" />\n");
                } else {
                    let msg = a.error.as_deref().unwrap_or("Assertion failed");
                    xml.push_str(">\n");
                    xml.push_str(&format!(
                        "      <failure message=\"{}\" />\n",
                        xml_escape(msg)
                    ));
                    xml.push_str("    </testcase>\n");
                }
            }
        }
    }

    xml.push_str("  </testsuite>\n</testsuites>\n");
    xml
}

/// Computes a side-by-side key diff across multiple environments (`key -> (env_name -> Option<val>)`).
pub fn environment_diff_matrix(
    envs: &[crate::types::Environment],
) -> BTreeMap<String, Vec<Option<(String, bool)>>> {
    let mut keys: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for env in envs {
        for v in &env.variables {
            if !v.key.trim().is_empty() && seen.insert(v.key.clone()) {
                keys.push(v.key.clone());
            }
        }
    }
    let mut matrix = BTreeMap::new();
    for k in keys {
        let row = envs
            .iter()
            .map(|e| {
                e.variables
                    .iter()
                    .find(|v| v.key == k && v.enabled)
                    .map(|v| (v.value.clone(), v.is_secret.unwrap_or(false)))
            })
            .collect();
        matrix.insert(k, row);
    }
    matrix
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ForeignKeyDef;

    fn sample_response() -> ApiResponse {
        ApiResponse {
            status: 200,
            status_text: "OK".into(),
            time_ms: 42,
            size_bytes: 128,
            headers: HashMap::from([("Content-Type".into(), "application/json; charset=utf-8".into())]),
            cookies: vec![],
            data: json!({
                "auth": { "token": "tok_xyz_99" },
                "users": [
                    { "id": 101, "email": "ada@example.com" },
                    { "id": 102, "email": "grace@example.com" }
                ]
            }),
            timestamp: "2026-12-26T00:00:00Z".into(),
            http_version: Some("HTTP/1.1".into()),
            remote_addr: None,
            test_results: vec![],
            console_logs: vec![],
        }
    }

    #[test]
    fn jsonpath_assertions_and_response_chaining_work_end_to_end() {
        let resp = sample_response();
        assert_eq!(
            extract_response_value(&resp, "$.users[0].email"),
            Some(json!("ada@example.com"))
        );
        assert_eq!(extract_response_value(&resp, "$.users.length"), Some(json!(2)));
        assert_eq!(
            extract_response_value(&resp, "header.content-type"),
            Some(json!("application/json; charset=utf-8"))
        );

        let asserts = vec![
            ApiAssertion {
                id: "1".into(),
                source: "status".into(),
                op: AssertionOp::Eq,
                expected: "200".into(),
                enabled: true,
            },
            ApiAssertion {
                id: "2".into(),
                source: "$.users.length".into(),
                op: AssertionOp::Gte,
                expected: "2".into(),
                enabled: true,
            },
            ApiAssertion {
                id: "3".into(),
                source: "timeMs".into(),
                op: AssertionOp::Lt,
                expected: "500".into(),
                enabled: true,
            },
            ApiAssertion {
                id: "4".into(),
                source: "$.users[0].email".into(),
                op: AssertionOp::Contains,
                expected: "@example.com".into(),
                enabled: true,
            },
        ];
        let results = evaluate_assertions(&asserts, &resp);
        assert_eq!(results.len(), 4);
        assert!(results.iter().all(|r| r.passed), "{results:?}");

        let extractors = vec![ResponseExtractor {
            id: "e1".into(),
            source: "$.auth.token".into(),
            target_var: "ACCESS_TOKEN".into(),
            enabled: true,
        }];
        let vars = apply_response_extractors(&extractors, &resp);
        assert_eq!(vars.get("ACCESS_TOKEN").map(String::as_str), Some("tok_xyz_99"));
    }

    #[test]
    fn sql_safety_guard_blocks_readonly_and_flags_destructive_queries() {
        assert!(inspect_sql_safety("SELECT * FROM users;", true, true).is_none());
        let ro = inspect_sql_safety("INSERT INTO users VALUES (1);", true, false).unwrap();
        assert_eq!(ro.kind, SqlRiskKind::ReadOnlyBlocked);

        let drop_w = inspect_sql_safety("-- cleanup\nDROP TABLE orders;", false, true).unwrap();
        assert_eq!(drop_w.kind, SqlRiskKind::DestructiveDdl);

        let del_w = inspect_sql_safety("DELETE FROM orders;", false, true).unwrap();
        assert_eq!(del_w.kind, SqlRiskKind::UnfilteredUpdateOrDelete);

        assert!(inspect_sql_safety("DELETE FROM orders WHERE id = 5;", false, true).is_none());
    }

    #[test]
    fn schema_aware_autocomplete_suggests_alias_columns_and_fk_joins() {
        let tables = vec![
            TableSchema {
                name: "users".into(),
                object_type: "TABLE".into(),
                columns: vec![
                    ColumnDefinition { name: "id".into(), col_type: "INTEGER".into(), is_primary_key: true, ..Default::default() },
                    ColumnDefinition { name: "email".into(), col_type: "TEXT".into(), ..Default::default() },
                ],
                ..Default::default()
            },
            TableSchema {
                name: "orders".into(),
                object_type: "TABLE".into(),
                columns: vec![
                    ColumnDefinition { name: "id".into(), col_type: "INTEGER".into(), is_primary_key: true, ..Default::default() },
                    ColumnDefinition { name: "user_id".into(), col_type: "INTEGER".into(), ..Default::default() },
                ],
                foreign_keys: vec![ForeignKeyDef {
                    constraint_name: None,
                    column: "user_id".into(),
                    referenced_table: "users".into(),
                    referenced_column: "id".into(),
                    on_delete: None,
                    on_update: None,
                }],
                ..Default::default()
            },
        ];

        let cols = suggest_sql_completions("SELECT * FROM users u WHERE u.em", &tables, 8);
        assert!(cols.iter().any(|c| c.insert_text == "email"), "{cols:?}");

        let joins = suggest_sql_completions("SELECT * FROM orders JOIN u", &tables, 8);
        assert!(
            joins
                .iter()
                .any(|c| c.kind == "JOIN" && c.insert_text.contains("orders.user_id = users.id")),
            "{joins:?}"
        );
    }

    #[test]
    fn dotenv_parser_and_diff_and_schema_to_api_work() {
        let parsed = parse_dotenv("# comment\nexport API_URL=https://api.test\nDB_PASSWORD=\"s3cr3t#1\"\n");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].key, "API_URL");
        assert_eq!(parsed[0].is_secret, Some(false));
        assert_eq!(parsed[1].key, "DB_PASSWORD");
        assert_eq!(parsed[1].value, "s3cr3t#1");
        assert_eq!(parsed[1].is_secret, Some(true));

        let exported = format_dotenv(&parsed, true);
        assert!(exported.contains("DB_PASSWORD=CHANGE_ME"));

        let diff = diff_lines("a\nb\nc", "a\nx\nc");
        assert!(diff.iter().any(|d| d.kind == DiffLineKind::Removed && d.text == "b"));
        assert!(diff.iter().any(|d| d.kind == DiffLineKind::Added && d.text == "x"));

        let col = generate_api_collection_from_schema(
            "shop",
            &[TableSchema {
                name: "products".into(),
                object_type: "TABLE".into(),
                columns: vec![
                    ColumnDefinition { name: "id".into(), col_type: "INTEGER".into(), is_primary_key: true, auto_increment: true, ..Default::default() },
                    ColumnDefinition { name: "name".into(), col_type: "TEXT".into(), ..Default::default() },
                ],
                ..Default::default()
            }],
            "{{BASE_URL}}",
        );
        assert_eq!(col.requests.len(), 5);
        assert_eq!(col.requests[0].method, HttpMethod::GET);
        assert!(!col.requests[0].examples.is_empty());
    }
}
