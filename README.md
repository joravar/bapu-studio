# ⚡ Bapu Studio v2.1 — Pure-Rust Native Open-Source Developer Cockpit

<div align="center">

[![License: AGPL v3](https://img.shields.io/badge/License-AGPLv3-blue.svg)](https://www.gnu.org/licenses/agpl-3.0)
[![Native Rust CI](https://github.com/joravar/bapu-studio/actions/workflows/native-ci.yml/badge.svg)](https://github.com/joravar/bapu-studio/actions/workflows/native-ci.yml)
[![Release: v2.1.1](https://img.shields.io/badge/Release-v2.1.1-emerald.svg)](https://github.com/joravar/bapu-studio/releases/tag/v2.1.1)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-informational.svg)](https://github.com/joravar/bapu-studio/releases/tag/v2.1.1)
[![Website](https://img.shields.io/badge/Website-Live-brightgreen.svg)](https://joravar.github.io/bapu-studio/)
[![Sponsor](https://img.shields.io/badge/GitHub-Sponsor-pink.svg)](https://github.com/sponsors/joravar)

**A 100% pure-Rust native desktop cockpit (`egui` / `eframe`) + headless CI/CD CLI (`bapu`) uniting a Postman-class API Studio, a 33-Engine DBeaver-class Database IDE, Real-Time WebSocket/SSE Streams, an OS-Keychain Secrets Vault, and a Local/BYOK AI Copilot — with zero Electron, zero Chromium, zero Node.js, and zero JVM.**

[📦 Downloads](#-downloads) • [✨ What's New in v2.1](#-developer-power-features-v21) • [🗄️ 33 Database Engines](#️-33-supported-database-engines) • [📊 Feature Comparison](#-feature-comparison) • [🚀 Build from Source](#-quick-start-build-from-source) • [🔒 Security](#-security-privacy--trust-boundaries) • [💖 Sponsor](#-support--github-sponsors) • [📄 License](#-license)

</div>

---

## 🌟 Why Bapu Studio?

Developers shouldn't have to burn **2–4 GB of RAM** running an Electron API client alongside a Java/JVM database IDE just to test an HTTP endpoint, inspect a database schema, and manage `.env` secrets.

**Bapu Studio** is a ground-up **pure-Rust native desktop cockpit & CLI** (~44 MB standalone binary, sub-second cold start, minimal idle RAM) engineered for **simplicity, speed, clean-room openness, and 100% local privacy**.

```
┌──────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                     BAPU STUDIO v2.1 (NATIVE RUST)                                   │
├────────────────────────────────┬──────────────────────────────────┬──────────────────────────────────┤
│         🚀 API STUDIO          │    🗄️ 33-ENGINE DATABASE IDE     │     🔐 SECRETS, CLI & AI         │
│ • REST, GraphQL, Multipart, XML│ • Postgres, MSSQL, Oracle, MySQL │ • Pure-Rust Headless `bapu` CLI  │
│ • OAuth2, AWS SigV4, JWT HS256 │ • Snowflake, BigQuery, ClickHouse│ • OS Keychain + `.env` Diff Grid │
│ • No-Code Asserts + Chaining   │ • Mongo, Redis, Cassandra, Neo4j │ • Live WebSocket & SSE Studio    │
│ • Response Diff + Proxy/CA PEM │ • Safe Mode, Prod Tags & Cancel  │ • Local-Only Trust Inspector     │
│ • Runner, Mock, OpenAPI & Git  │ • SQL Autocomplete + Schema→API  │ • Local Ollama + OpenAI/Anthropic│
└────────────────────────────────┴──────────────────────────────────┴──────────────────────────────────┘
```

---

## 📦 Downloads

Standalone native desktop & CLI binaries are published on [GitHub Releases (`v2.1.1`)](https://github.com/joravar/bapu-studio/releases/tag/v2.1.1) alongside `SHA256SUMS.txt`:

| Operating System | Package | Format | Status |
| :--- | :--- | :--- | :--- |
| **🍏 macOS (Apple Silicon & Intel)** | [**Bapu-Studio-macos-arm64.dmg**](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/Bapu-Studio-macos-arm64.dmg) <br> [Bapu-Studio-macos-arm64.zip](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/Bapu-Studio-macos-arm64.zip) • [Intel x64 (.dmg)](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/Bapu-Studio-macos-x64.dmg) | `.dmg` & `.zip` (`Bapu Studio.app`) | ✅ **Signed & Notarized by Apple** |
| **🪟 Windows (x64)** | [**Bapu-Studio-Setup-x64.exe**](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/Bapu-Studio-Setup-x64.exe) (installer) <br> [Bapu-Studio-Portable-x64.exe](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/Bapu-Studio-Portable-x64.exe) (no install) <br> [bapu-studio-windows-x64.zip](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/bapu-studio-windows-x64.zip) | `.exe` installer, portable `.exe`, `.zip` | ✅ Ready to run *(unsigned — see note below)* |
| **🐧 Linux (x64)** | [**bapu-studio-linux-x64.tar.gz**](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/bapu-studio-linux-x64.tar.gz) | `.tar.gz` | ✅ Ready to run |
| **🖥️ Headless CI/CD CLI (`bapu`)** | [macOS arm64](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/bapu-cli-macos-arm64.tar.gz) • [macOS x64](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/bapu-cli-macos-x64.tar.gz) • [Linux x64](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/bapu-cli-linux-x64.tar.gz) • [Windows x64](https://github.com/joravar/bapu-studio/releases/download/v2.1.1/bapu-cli-windows-x64.zip) | Standalone `bapu` binary | ✅ Zero-Node CI/CD Runner |

> **Windows SmartScreen note:** macOS builds are signed and notarized by Apple; Windows builds are currently unsigned. Microsoft Defender SmartScreen will show an *"Unknown Publisher"* prompt on first launch — click **More info → Run anyway** to proceed.

---

### Release notes since v2.0.0

* **v2.1.1** — Added the in-app **Trust & Data Boundary Inspector** (`Local-Only` shield pill in the header) featuring a live on-disk JSON plaintext-secret scanner, OS keychain secret vault inventory, explicit user-initiated outbound network audit log, and sandbox boundary summary; consolidated macOS arm64 & x64 release builds into a single macOS runner job.
* **v2.1.0** — Major developer-productivity release: standalone pure-Rust headless CI/CD CLI (`bapu` with JUnit XML & JSON reporting); no-code assertions & declarative response chaining (`$.token -> ENV_VAR`); color-coded API Response Diff viewer; native SQL/JSON/JS syntax highlighting; schema-aware SQL autocomplete (tables, alias columns, FK `JOIN`s); DB Environment Tags (`LOCAL`/`DEV`/`STAGING`/`PROD`), Read-Only Mode, Safe Mode confirmation modal, and active Query Cancel; `{{ENV_VAR}}` DB connection interpolation; one-click Database Schema → REST CRUD API generator; per-request HTTP Proxy & Custom Root CA PEM; `.env` import/export & side-by-side Environment Diff Matrix; persistent open API tabs with unsaved `•` indicators.
* **v2.0.3** — Security & reliability hardening: OS keychain protection for request auth secrets, mTLS private keys, and credential-bearing DB URIs (plus Git-sync secret stripping); SSH `known_hosts` + TOFU host-key verification; MSSQL URL TLS validation by default; Boa JS sandbox loop/recursion limits; RFC 6265 Cookie Jar origin scoping; shared DB driver pool reuse & instant metadata row counts; live active tab labels & per-tab response preservation; full AGPLv3 `LICENSE` & dynamic macOS bundle versions.
* **v2.0.2** — Postman-style multi-tab request editor (open several requests at once without losing unsaved edits); fixed the collection "+" button, which was saving whatever request was currently active into the collection instead of creating a new blank one.
* **v2.0.1** — Added a Windows `Setup.exe` installer (NSIS-built, alongside the existing portable `.exe`); real hand-written release notes instead of a bare changelog link; fixed a macOS release build failure (ODBC was linking `libodbc` at compile time with no install step for it) and a Windows release build failure (NSIS isn't preinstalled on the runner image); added a direct "Import Bapu Studio JSON" option for collections already in the app's own format.

---

## ✨ What's New in v2.0.0

### 🦀 1. 100% Pure-Rust Native Desktop Architecture (`egui` / `eframe`)
* Replaced Electron, Chromium, Node.js, and bundled JS/WASM drivers with a single native Rust workspace (`native/crates/bapu-core` + `native/crates/bapu-app`).
* Instant cold startup, crisp vector icons & SVG brand logos (`resvg`), responsive 2D-resizable floating studio windows, and persistent Dark/Light HSL themes.

### 🗄️ 2. Universal 33-Engine Database Studio (Zero OCI / Zero JDBC)
* Expanded from 5 engines to **33 relational, analytical/OLAP, cloud warehouse, NoSQL, graph, search, time-series, and enterprise ODBC engines** — including **pure-Rust Microsoft SQL Server / Azure SQL (`tiberius` TDS)** and **pure-Rust Oracle Database 19c/21c/23ai (`oracle-rs` TNS)** with **zero** Oracle Instant Client or Java dependencies.
* **DBeaver Community + PRO Feature Set**:
  * **Interactive Vector ER Diagram (ERD)**: Auto-layout entity cards, live zoom/drag, PK/FK Crow's-foot connectors, plus **Mermaid (`erDiagram`)** and **standalone SVG** export.
  * **Visual Table Designer (Forward Engineering)**: Design columns, types, PKs, defaults, and FK constraints visually with live dialect-accurate `CREATE TABLE` DDL preview and one-click execution.
  * **Power SQL Editor**: Multi-tab persistent SQL scratchpads, dialect **SQL Formatter**, **Multi-Statement Script Runner** (`Alt+X`), interactive `:param` / `${param}` parameter binding bar, dialect `EXPLAIN` plans, and saved SQL snippets.
  * **Transactional Data Grid & FK Navigation**: Inline search, column filter operators, click-header sorting, pagination, **bidirectional Foreign Key hyperlink navigation** (outgoing parent lookup + incoming child references), **Record & Column Stats Inspector**, and transactional staged edits (`BEGIN`/`COMMIT`/`ROLLBACK` via `Ctrl+S`).
  * **8-Format Data Export & CSV/JSON Import Wizard**: Export any result to `CSV`, `TSV`, `JSON`, `NDJSON`, `SQL INSERT`, `Markdown`, `HTML`, or `XML`; import RFC-4180 CSV or JSON arrays with interactive source-to-target column mapping.
  * **Schema Compare, PK Data Compare, FK-Aware Mock Data & Server Health**: Diff schemas across connections to generate `ALTER`/`CREATE` migration DDL, diff table rows by Primary Key to generate `INSERT`/`UPDATE`/`DELETE` sync scripts, seed realistic FK-valid mock rows, and inspect live server sessions/metrics.

### 🚀 3. Complete Postman-Class API Studio
* **Full Protocol & Payload Matrix**: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`, automatic `:param` / `{param}` path variables, query params, JSON, XML, Raw, `x-www-form-urlencoded`, `multipart/form-data` (fields + binary file uploads), and **GraphQL** (query + variables + one-click schema introspection).
* **Enterprise Auth**: Bearer, Basic, API Key (header or query), **OAuth 2.0** (`client_credentials` & `password` grant live token fetcher), **AWS Signature v4** (pure-Rust canonical request & HMAC-SHA256 signing), and **JWT HS256** generator.
* **Scoped Variables, Cookie Jar & Air-Gapped JS Scripting**: `Iteration > Environment > Collection > Global > Dynamic` (`{{$guid}}`, `{{$timestamp}}`, `{{$randomEmail}}`, etc.), RFC-6265 domain/path Cookie Jar, sandboxed `boa_engine` JS scripts (`bapu.*` / `pm.*` + `setNextRequest`), and **0ms Smart Assertion Generator**.
* **Collection Runner, Local Mock Server, 8-Language Codegen & Spec I/O**: Data-driven CSV/JSON Collection Runner with `avg`/`p95` latency metrics, local HTTP Mock Server from saved response examples, 8-language client code generator (`cURL`, `Rust reqwest`, `Python`, `JS fetch`, `Go`, `Java`, `C#`, `PHP`), and lossless **OpenAPI 3.0/3.1**, **HAR 1.2**, **Postman v2.1**, **cURL**, **Markdown API Docs**, and **1-file-per-request Git folder sync**.

### ✨ Developer Power Features (v2.1+)

Engineered from developer workflows across Postman, Bruno, Yaak, Hoppscotch, TablePlus, DataGrip, and DBeaver — all 100% pure Rust and offline-first:

* **🖥️ Headless CI/CD CLI Runner (`bapu`)**: Pure-Rust zero-Node replacement for Newman (`bapu-cli`) supporting Git-synced folders, Bapu JSON, Postman v2.1, and OpenAPI 3.x specs, `.env` or JSON environments, CSV/JSON data-driven iterations, and native **JUnit XML** + **JSON** test reports (`bapu run ./collection --env .env --junit report.xml` & `bapu convert ... --to openapi|postman|markdown`).
* **✅ No-Code Assertions & Declarative Response Chaining**: Visually assert `status`, `timeMs`, `sizeBytes`, `header.<name>`, and `$.json.path[0]` rules alongside sandboxed JS tests, and automatically chain response values (`$.access_token -> AUTH_TOKEN`) into your active environment without writing boilerplate scripts.
* **🔍 API Response Diff Viewer**: Pin any response as a baseline (or diff against saved Examples) with a color-coded line-by-line diff view to spot regressions instantly.
* **🎨 Fast Native Syntax Highlighting**: Zero-dependency `egui::text::LayoutJob` syntax highlighting for **SQL**, **JSON** (request bodies & responses), and **JavaScript** (pre-request & test scripts) in both Dark and Light modes.
* **🧠 Schema-Aware SQL Autocomplete**: Instant table, alias column (`u.email`), and foreign-key `JOIN ... ON` completion chips driven by your introspected database schema.
* **🛡️ Production Safety Guardrails & Query Cancel**: Color-coded Database Environment Tags (`LOCAL`, `DEV`, `STAGING`, `PROD` with crimson banner), **Read-Only Mode** (blocks writes/DDL/grid commits), **Safe Mode** confirmation modal before `DROP`, `TRUNCATE`, `ALTER ... DROP`, or unfiltered `DELETE`/`UPDATE`, and one-click **Cancel (`■`)** for running queries.
* **🔗 Environment-Linked DB Connections**: Use `{{ENV_VAR}}` templates directly inside database hosts, ports, usernames, passwords, URIs, and SSH jump hosts so switching environments switches both API and Database targets seamlessly.
* **⚡ One-Click Database Schema → REST CRUD API Generator**: Turn any introspected database table set into a ready-to-run REST API Collection (`GET` list/by-id, `POST`, `PUT`, `DELETE`) complete with path params, JSON bodies, declarative assertions, and saved Mock Server examples.
* **🌐 Corporate Proxy & Custom Root CA PEM**: Per-request HTTP/HTTPS proxy URL (`http://127.0.0.1:8080` or `{{HTTP_PROXY}}`) and custom PEM Root CA certificates for internal PKI / mTLS environments.
* **📄 `.env` Import/Export & Side-by-Side Environment Diff Matrix**: Import `.env` files with automatic secret detection, export redacted `.env.example` templates, compare variable values across all environments in a single matrix, and keep open API tabs (with unsaved `•` dirty indicators) persisted across restarts.

---

## 🗄️ 33 Supported Database Engines

| Category | Engines | Native Rust Driver / Protocol |
| :--- | :--- | :--- |
| **Relational & Distributed SQL (13)** | **PostgreSQL**, **CockroachDB**, **YugabyteDB**, **TimescaleDB** | `sqlx` async PostgreSQL wire protocol + TLS + SSH |
| | **Microsoft SQL Server (MSSQL)**, **Azure SQL / Synapse** | `tiberius` pure-Rust TDS 7.3 / 8.0 wire protocol |
| | **Oracle Database (19c / 21c / 23ai)** | `oracle-rs` pure-Rust Oracle Net (TNS) thin protocol |
| | **MySQL**, **MariaDB**, **TiDB** | `sqlx` async MySQL/MariaDB wire protocol + TLS + SSH |
| | **SQLite** | `sqlx` embedded native SQLite3 (`:memory:` or file) |
| | **Turso / libSQL** | Native Hrana `/v2/pipeline` HTTP SQL protocol |
| | **Firebird** | `odbc-api` native ODBC 3.8 driver |
| **Analytical, OLAP & Cloud Warehouses (9)** | **ClickHouse** | Native HTTP SQL (`FORMAT JSON` + `JSONEachRow` + `system.columns`) |
| | **Snowflake** | Native Snowflake SQL REST API v2 (`/api/v2/statements`) |
| | **Google BigQuery** | Native BigQuery Jobs Query REST API |
| | **Databricks SQL** | Native Statement Execution API (`/api/2.0/sql/statements`) |
| | **Amazon Redshift** | `sqlx` PostgreSQL wire protocol (`5439`) |
| | **Trino / Presto** | Native `/v1/statement` multi-page async cursor protocol |
| | **QuestDB** | Native `/exec` HTTP SQL API |
| | **DuckDB**, **Teradata Vantage** | `odbc-api` native ODBC 3.8 bridge |
| **NoSQL, Wide-Column, Graph, Search & Time-Series (8)** | **MongoDB / AWS DocumentDB** | `mongodb` v3 BSON wire protocol + session transactions |
| | **Apache Cassandra**, **ScyllaDB** | `cdrs-tokio` pure-Rust CQL v4/v5 binary protocol + `BATCH` |
| | **Redis / Valkey / Dragonfly** | `redis` async RESP2/RESP3 wire protocol |
| | **Elasticsearch / OpenSearch** | Native `/_sql?format=json` + JSON Query DSL `/_search` |
| | **Neo4j** | Native Transactional HTTP Cypher API (`/db/{db}/tx/commit`) |
| | **InfluxDB** | Native `/query` InfluxQL time-series API |
| | **Apache CouchDB** | Native Mango `/_find` + `/_all_dbs` REST API |
| **Enterprise RDBMS & Universal ODBC (3)** | **IBM Db2**, **SAP HANA**, **Generic ODBC** | `odbc-api` (Sybase ASE, Informix, Vertica, Exasol, Netezza, Access, etc.) |

---

## 📊 Feature Comparison

| Capability | Postman | Bruno / Yaak | DBeaver PRO / CE | TablePlus | **Bapu Studio (OSS)** |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Runtime Architecture** | Electron + Cloud | Electron / Tauri | Java / Eclipse JVM | Native | **100% Pure Rust (`egui` / `eframe`)** |
| **Binary Footprint** | ~400 MB+ | ~120–250 MB | ~250 MB+ (with JRE) | ~90 MB | **~44 MB Single Native Binary** |
| **100% Offline-First / Zero Telemetry** | ❌ | ✅ | ✅ (CE) | ✅ | **✅ 100% Local + Zero Telemetry** |
| **Unified API Client + Database IDE** | ❌ (API only) | ❌ (API only) | ❌ (DB only) | ❌ (DB only) | **✅ Unified Cockpit (+ Schema → API CRUD)** |
| **Database Engines Supported** | N/A | N/A | SQL + NoSQL (PRO) | ~15 | **✅ 33 Engines + Safe Mode / Prod Tags** |
| **Interactive ERD + Schema/Data Diff** | N/A | N/A | ✅ (Diff in PRO) | ❌ | **✅ Built-in Free & Open Source** |
| **No-Code Assertions, Chaining & Response Diff** | ⚠️ Partial | ✅ | N/A | N/A | **✅ Visual Asserts + Chaining + Diff** |
| **Headless CI/CD CLI (JUnit XML)** | Newman (Node) | `bru` (Node) | N/A | N/A | **✅ Pure-Rust `bapu` CLI (Zero Node)** |
| **OS-Keychain Vault + `.env` Diff Matrix** | ⚠️ Cloud Vault | ⚠️ Partial | ⚠️ Master Password | ✅ | **✅ Native OS Keychain + `.env` Matrix** |
| **WebSocket & SSE Stream Studio** | ⚠️ Separate | ⚠️ Partial | ❌ | ❌ | **✅ Dedicated Live Stream Studio** |
| **Local Ollama + BYOK AI Copilot** | ❌ Cloud Postbot | ❌ | ⚠️ Add-on | ❌ | **✅ Local Ollama + OpenAI/Anthropic** |
| **License** | Proprietary | MIT / Commercial | Apache 2.0 / Commercial | Proprietary | **Open Source (`AGPL-3.0-or-later`)** |

---

## 🚀 Quick Start (Build from Source)

### Prerequisites
* **Rust stable toolchain** (`1.82+`, via [rustup.rs](https://rustup.rs))
* **Linux only**: `sudo apt-get install -y pkg-config cmake libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libgtk-3-dev libdbus-1-dev`

### Build, Test & Run Native Desktop App + CLI
```bash
git clone https://github.com/joravar/bapu-studio.git
cd bapu-studio/native

# Run all unit, protocol, Postman parity, DBeaver parity, and UI tests
cargo test --workspace

# Launch Bapu Studio desktop cockpit in optimized release mode
cargo run --release -p bapu-app

# Run a collection headlessly in CI/CD with .env secrets and JUnit XML reporting
cargo run --release -p bapu-cli -- run ./my-collection --env .env --junit test-results.xml

# Convert a collection to OpenAPI 3.0, Postman v2.1, or Markdown API docs
cargo run --release -p bapu-cli -- convert ./my-collection --to openapi --out openapi.json
```

---

## 🔒 Security, Privacy & Trust Boundaries

Bapu Studio includes a built-in **Trust & Data Boundary Inspector** (click the emerald **`Local-Only`** shield pill in the top header) that live-scans your local JSON files for plaintext secrets, inventories OS-keychain entries without revealing values, and logs every user-initiated outbound network call so every boundary is legible and verifiable at runtime.

| Boundary | What Lives Here | Outbound / Disk Policy |
| :--- | :--- | :--- |
| **OS Keychain (`keyring`)** | DB passwords & credential URIs, SSH keys/passphrases, mTLS private keys, API auth tokens/secrets, Secret Env/Global/Collection vars, BYOK AI keys | Stored exclusively in **macOS Keychain**, **Windows Credential Manager (DPAPI)**, or **Linux Secret Service** — never written to disk JSON or Git-synced folders |
| **Local App Data (`data_dir`)** | Sanitized `collections.json`, `databases.json`, `environments.json`, `globals.json`, `open_tabs.json`, `cookies.json`, `history.json`, `sql_tabs.json`, `known_hosts` | 100% local plain files; live-verifiable via the in-app **Re-Scan Disk JSON** audit |
| **Outbound Network** | Only explicit user actions: API Send/Runner, DB queries/schema, WebSocket/SSE streams, and optional AI Copilot (`localhost` Ollama or BYOK) | **Zero** background calls, **zero** analytics/telemetry, **zero** crash reporters, **zero** forced cloud sync — every call recorded in the in-app **Outbound Audit Log** |
| **JS Script Sandbox (`boa_engine`)** | Pre-request and post-response test scripts (`bapu.*` / `pm.*`) | Pure-Rust air-gapped engine: zero filesystem, network, process, or keychain access; 5-second timeout + bounded loop/recursion caps |
| **Protocol & Prod Safety** | SSH tunnels (`known_hosts` + TOFU), MSSQL TLS validation by default, RFC 6265 origin-scoped Cookie Jar, DB `PROD` tags / Read-Only / Safe Mode | Blocks cross-domain cookie injection, mismatched SSH host keys, and unconfirmed `DROP`/`TRUNCATE`/unfiltered `DELETE`/`UPDATE` |

* See [SECURITY.md](SECURITY.md) for full details and vulnerability reporting.

---

## ⚖️ Legal, Trademark & Clean-Room Notice

* **Nominative Fair Use:** Postman®, DBeaver®, TablePlus®, PostgreSQL®, Microsoft SQL Server®, Oracle®, MySQL®, MariaDB®, Snowflake®, Google BigQuery®, Databricks®, ClickHouse®, MongoDB®, Redis®, Cassandra®, Neo4j®, Elasticsearch®, IBM Db2®, SAP HANA®, and other third-party product names or trademarks mentioned are the property of their respective owners and are referenced strictly for descriptive interoperability and comparison. No affiliation or endorsement is implied.
* **100% Clean-Room Independent Implementation:** All source code, protocol adapters, and UI layouts in Bapu Studio are original works authored cleanly from public RFCs, wire-protocol specs, and permissive (`MIT` / `Apache-2.0`) Rust crates, distributed under **GNU AGPLv3 (`AGPL-3.0-or-later`)**.
* **No Warranty ("AS IS"):** Provided without warranty of any kind under Sections 15–16 of the GNU AGPLv3. Always review SQL/DDL/migration statements before executing against production systems.

---

## 💖 Support & GitHub Sponsors

Bapu Studio is independent, community-backed open-source software. Support ongoing development on [GitHub Sponsors](https://github.com/sponsors/joravar).

---

## 📄 License

Licensed under the **GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`)** — see [LICENSE](LICENSE).
