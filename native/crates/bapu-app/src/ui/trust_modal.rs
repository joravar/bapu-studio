//! Trust & Data Boundary Inspector ("Trust Layer") — makes every local/network/disk/keychain
//! boundary legible and verifiable at runtime.

use crate::app::BapuApp;
use crate::ui::widgets::{badge_pill, paint_icon, VectorIcon};
use egui::{Frame, Margin, RichText, Rounding, Stroke};

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn render_window(app: &mut BapuApp, ctx: &egui::Context) {
    let pal = app.palette();
    let mut open = app.trust_modal_open;

    if app.last_disk_scan.is_none() {
        app.last_disk_scan = Some(app.storage.scan_disk_for_plaintext_secrets());
    }

    let disk_files = app.storage.audit_disk_files();
    let data_dir_str = app.storage.data_dir().display().to_string();

    // Compute live OS-Keychain secret inventory counts (never reveals values)
    let env_secret_count: usize = app
        .environments
        .iter()
        .flat_map(|e| e.variables.iter())
        .filter(|v| v.is_secret.unwrap_or(false) && !v.value.is_empty())
        .count();
    let global_secret_count: usize = app
        .globals
        .iter()
        .filter(|v| v.is_secret.unwrap_or(false) && !v.value.is_empty())
        .count();
    let col_var_secret_count: usize = app
        .collections
        .iter()
        .flat_map(|c| c.variables.iter())
        .filter(|v| v.is_secret.unwrap_or(false) && !v.value.is_empty())
        .count();
    let req_auth_secret_count: usize = app
        .collections
        .iter()
        .flat_map(|c| c.requests.iter())
        .map(|r| {
            let a = &r.auth_config;
            [
                &a.token,
                &a.password,
                &a.api_key_value,
                &a.oauth_client_secret,
                &a.aws_secret_key,
                &a.aws_session_token,
                &a.jwt_secret,
            ]
            .iter()
            .filter(|s| s.as_deref().is_some_and(|v| !v.is_empty() && !v.trim().starts_with("{{")))
            .count()
        })
        .sum();
    let db_secret_count: usize = app
        .databases
        .iter()
        .map(|db| {
            [
                &db.password,
                &db.ssh_password,
                &db.ssh_private_key,
                &db.ssl_client_key,
            ]
            .iter()
            .filter(|s| s.as_deref().is_some_and(|v| !v.is_empty() && !v.trim().starts_with("{{")))
            .count()
        })
        .sum();
    let ai_key_count = usize::from(!app.ai_api_key.trim().is_empty());

    let keychain_backend = if cfg!(target_os = "macos") {
        "macOS Keychain"
    } else if cfg!(target_os = "windows") {
        "Windows Credential Manager (DPAPI)"
    } else {
        "Linux Secret Service (libsecret / KWallet)"
    };

    egui::Window::new("Trust & Data Boundary Inspector")
        .open(&mut open)
        .resizable(true)
        .default_size([720.0, 560.0])
        .min_size([560.0, 400.0])
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Header Trust Banner
                Frame::none()
                    .fill(pal.accent_emerald.gamma_multiply(0.10))
                    .stroke(Stroke::new(1.0_f32, pal.accent_emerald.gamma_multiply(0.4)))
                    .rounding(Rounding::same(8.0_f32))
                    .inner_margin(Margin::same(12.0_f32))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            paint_icon(ui, VectorIcon::ShieldKey, 16.0, pal.accent_emerald);
                            ui.label(
                                RichText::new("100% Local-First • Zero Telemetry • Auditable Boundaries")
                                    .size(13.0)
                                    .strong()
                                    .color(pal.accent_emerald),
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Bapu Studio makes zero background network calls, has no analytics SDKs, no crash reporters, and no cloud sync. Every outbound connection below is explicitly triggered by you.",
                            )
                            .size(11.5)
                            .color(pal.text_muted),
                        );
                    });

                ui.add_space(12.0);

                // Section 1: Live Disk JSON Plaintext-Secret Verification
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("1. On-Disk Storage Boundary")
                            .size(13.0)
                            .strong()
                            .color(pal.text_main),
                    );
                    if ui.small_button("Re-Scan Disk JSON").clicked() {
                        app.last_disk_scan =
                            Some(app.storage.scan_disk_for_plaintext_secrets());
                    }
                    if ui.small_button("Copy Data Dir").clicked() {
                        ui.ctx().copy_text(data_dir_str.clone());
                    }
                });
                ui.label(
                    RichText::new(format!("Directory: {data_dir_str}"))
                        .size(11.0)
                        .monospace()
                        .color(pal.text_dim),
                );
                ui.add_space(4.0);
                if let Some(ref scan) = app.last_disk_scan {
                    if scan.findings.is_empty() {
                        badge_pill(
                            ui,
                            &format!(
                                "PASS: 0 plaintext secrets detected across {} JSON file(s)",
                                scan.files_scanned
                            ),
                            pal.accent_emerald,
                        );
                    } else {
                        badge_pill(
                            ui,
                            &format!(
                                "ALERT: {} finding(s) across {} JSON file(s)",
                                scan.findings.len(),
                                scan.files_scanned
                            ),
                            pal.accent_rose,
                        );
                        for finding in &scan.findings {
                            ui.label(
                                RichText::new(format!("  • {finding}"))
                                    .size(11.0)
                                    .monospace()
                                    .color(pal.accent_rose),
                            );
                        }
                    }
                }
                ui.add_space(6.0);
                Frame::none()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .rounding(Rounding::same(6.0_f32))
                    .inner_margin(Margin::same(8.0_f32))
                    .show(ui, |ui| {
                        egui::Grid::new("trust_disk_files_grid")
                            .num_columns(4)
                            .spacing([10.0, 4.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(RichText::new("File").size(11.0).strong().color(pal.text_muted));
                                ui.label(RichText::new("Size").size(11.0).strong().color(pal.text_muted));
                                ui.label(RichText::new("Purpose").size(11.0).strong().color(pal.text_muted));
                                ui.label(RichText::new("Secret Policy").size(11.0).strong().color(pal.text_muted));
                                ui.end_row();
                                for f in &disk_files {
                                    ui.label(RichText::new(&f.filename).size(11.0).monospace().color(pal.text_main));
                                    ui.label(RichText::new(format_bytes(f.size_bytes)).size(11.0).monospace().color(pal.text_dim));
                                    ui.label(RichText::new(f.purpose).size(11.0).color(pal.text_muted));
                                    ui.label(RichText::new(f.secret_policy).size(11.0).color(pal.accent_emerald));
                                    ui.end_row();
                                }
                            });
                    });

                ui.add_space(12.0);

                // Section 2: OS Keychain Secret Inventory
                ui.label(
                    RichText::new(format!("2. OS Keychain Secret Vault ({keychain_backend})"))
                        .size(13.0)
                        .strong()
                        .color(pal.text_main),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    badge_pill(ui, &format!("DB Credentials: {db_secret_count}"), pal.accent_primary);
                    badge_pill(ui, &format!("API Auth Secrets: {req_auth_secret_count}"), pal.accent_cyan);
                    badge_pill(ui, &format!("Env Secrets: {env_secret_count}"), pal.accent_emerald);
                    badge_pill(ui, &format!("Global Secrets: {global_secret_count}"), pal.accent_violet);
                    badge_pill(ui, &format!("Collection Secrets: {col_var_secret_count}"), pal.accent_amber);
                    badge_pill(ui, &format!("AI BYOK Keys: {ai_key_count}"), pal.accent_pink);
                });

                ui.add_space(12.0);

                // Section 3: Explicit Outbound Network Audit Log
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "3. Outbound Network Audit Log ({} user-initiated call(s) this session)",
                            app.outbound_audit.len()
                        ))
                        .size(13.0)
                        .strong()
                        .color(pal.text_main),
                    );
                    if !app.outbound_audit.is_empty() && ui.small_button("Clear").clicked() {
                        app.outbound_audit.clear();
                    }
                });
                ui.add_space(4.0);
                Frame::none()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .rounding(Rounding::same(6.0_f32))
                    .inner_margin(Margin::same(8.0_f32))
                    .show(ui, |ui| {
                        if app.outbound_audit.is_empty() {
                            ui.label(
                                RichText::new(
                                    "0 outbound connections made this session — proof of zero background telemetry or phone-home traffic.",
                                )
                                .size(11.5)
                                .color(pal.accent_emerald),
                            );
                        } else {
                            egui::Grid::new("trust_outbound_grid")
                                .num_columns(4)
                                .spacing([10.0, 4.0])
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.label(RichText::new("Time").size(11.0).strong().color(pal.text_muted));
                                    ui.label(RichText::new("Channel").size(11.0).strong().color(pal.text_muted));
                                    ui.label(RichText::new("Target").size(11.0).strong().color(pal.text_muted));
                                    ui.label(RichText::new("Trigger").size(11.0).strong().color(pal.text_muted));
                                    ui.end_row();
                                    for entry in app.outbound_audit.iter().rev().take(40) {
                                        ui.label(RichText::new(&entry.timestamp).size(11.0).monospace().color(pal.text_dim));
                                        ui.label(RichText::new(entry.category).size(11.0).strong().color(pal.accent_cyan));
                                        ui.label(RichText::new(&entry.target).size(11.0).monospace().color(pal.text_main));
                                        ui.label(RichText::new(entry.initiated_by).size(11.0).color(pal.text_muted));
                                        ui.end_row();
                                    }
                                });
                        }
                    });

                ui.add_space(12.0);

                // Section 4: Sandbox & Security Guardrails
                ui.label(
                    RichText::new("4. Execution & Protocol Security Boundaries")
                        .size(13.0)
                        .strong()
                        .color(pal.text_main),
                );
                ui.add_space(4.0);
                for (title, detail) in [
                    (
                        "Air-Gapped JS Script Sandbox (boa_engine)",
                        "No network/fetch, no filesystem, no child process, 5s timeout, bounded loop & recursion limits.",
                    ),
                    (
                        "SSH Bastion Host-Key Verification",
                        "Verifies server host keys against ~/.ssh/known_hosts + local TOFU store; rejects mismatched keys.",
                    ),
                    (
                        "RFC 6265 Origin-Scoped Cookie Jar",
                        "Strict domain/path matching and expiry enforcement prevents cross-domain cookie injection.",
                    ),
                    (
                        "Database Production Guardrails",
                        "Environment color tags (PROD banner), Read-Only Mode, Safe Mode confirmation modal, and active Query Cancel.",
                    ),
                ] {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("•").color(pal.accent_emerald).strong());
                        ui.label(RichText::new(title).size(11.5).strong().color(pal.text_main));
                        ui.label(RichText::new("—").color(pal.text_dim));
                        ui.label(RichText::new(detail).size(11.2).color(pal.text_muted));
                    });
                }
            });
        });

    app.trust_modal_open = open;
}
