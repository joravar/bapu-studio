use crate::app::BapuApp;
use crate::ui::widgets::{
    badge_pill, card_frame, compact_card_frame, paint_icon, primary_button, VectorIcon,
};
use bapu_core::types::KeyValuePair;
use egui::{vec2, RichText};

pub fn render(app: &mut BapuApp, ui: &mut egui::Ui) {
    let pal = app.palette();

    let Some(env_name) = app
        .environments
        .get(app.active_env_index)
        .map(|e| e.name.clone())
    else {
        ui.label("No environment selected.");
        return;
    };

    compact_card_frame(&pal).show(ui, |ui| {
        ui.horizontal(|ui| {
            paint_icon(ui, VectorIcon::ShieldKey, 22.0, pal.accent_primary);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Environment, Global & Dynamic Secrets Matrix")
                            .size(16.0)
                            .strong()
                            .color(pal.text_main),
                    );
                    badge_pill(ui, &env_name, pal.accent_cyan);
                    badge_pill(ui, "OS KEYCHAIN BACKED", pal.accent_emerald);
                });
                ui.label(
                    RichText::new(
                        "Precedence: Iteration Data > Active Environment > Collection > Globals > Dynamic ({{$guid}}, {{$randomEmail}}, {{$timestamp}}).",
                    )
                    .size(11.8)
                    .color(pal.text_muted),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "+ Add Env Var", true).clicked() {
                    if let Some(env) = app.environments.get_mut(app.active_env_index) {
                        env.variables.push(KeyValuePair {
                            id: uuid::Uuid::new_v4().to_string(),
                            key: "NEW_SECRET_KEY".into(),
                            value: String::new(),
                            enabled: true,
                            is_secret: Some(true),
                        });
                        app.persist();
                    }
                }
                if ui.button("+ Add Global Var").clicked() {
                    app.globals.push(KeyValuePair {
                        id: uuid::Uuid::new_v4().to_string(),
                        key: "GLOBAL_VAR".into(),
                        value: String::new(),
                        enabled: true,
                        is_secret: Some(false),
                    });
                    app.persist();
                }
                if ui.button("Import .env").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("dotenv", &["env", "txt"])
                        .pick_file()
                    {
                        if let Ok(raw) = std::fs::read_to_string(&path) {
                            let parsed = bapu_core::developer_tools::parse_dotenv(&raw);
                            if let Some(env) = app.environments.get_mut(app.active_env_index) {
                                for new_v in parsed {
                                    if let Some(existing) =
                                        env.variables.iter_mut().find(|v| v.key == new_v.key)
                                    {
                                        existing.value = new_v.value;
                                        existing.is_secret = new_v.is_secret;
                                        existing.enabled = true;
                                    } else {
                                        env.variables.push(new_v);
                                    }
                                }
                                app.persist();
                            }
                        }
                    } else {
                        app.dotenv_import_open = !app.dotenv_import_open;
                    }
                }
                if ui.button("Export .env").clicked() {
                    if let Some(env) = app.environments.get(app.active_env_index) {
                        let content = bapu_core::developer_tools::format_dotenv(&env.variables, true);
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(format!("{}.env.example", env.name.to_ascii_lowercase()))
                            .save_file()
                        {
                            let _ = std::fs::write(path, content);
                        }
                    }
                }
                if ui.button("Env Diff").on_hover_text("Compare variables across all environments").clicked() {
                    app.env_diff_open = !app.env_diff_open;
                }
                if ui.button("Copy .env").clicked() {
                    if let Some(env) = app.environments.get(app.active_env_index) {
                        let dotenv = bapu_core::developer_tools::format_dotenv(&env.variables, false);
                        ui.output_mut(|o| o.copied_text = dotenv);
                    }
                }
            });
        });
    });

    if app.dotenv_import_open {
        ui.add_space(6.0);
        card_frame(&pal).show(ui, |ui| {
            ui.label(RichText::new("Paste .env content (secrets auto-detected for OS Keychain):").size(12.0).strong());
            ui.add(
                egui::TextEdit::multiline(&mut app.dotenv_import_text)
                    .code_editor()
                    .desired_rows(4)
                    .desired_width(ui.available_width()),
            );
            ui.horizontal(|ui| {
                if primary_button(ui, "Merge into Active Environment", !app.dotenv_import_text.trim().is_empty()).clicked() {
                    let parsed = bapu_core::developer_tools::parse_dotenv(&app.dotenv_import_text);
                    if let Some(env) = app.environments.get_mut(app.active_env_index) {
                        for new_v in parsed {
                            if let Some(existing) = env.variables.iter_mut().find(|v| v.key == new_v.key) {
                                existing.value = new_v.value;
                                existing.is_secret = new_v.is_secret;
                                existing.enabled = true;
                            } else {
                                env.variables.push(new_v);
                            }
                        }
                        app.persist();
                    }
                    app.dotenv_import_text.clear();
                    app.dotenv_import_open = false;
                }
                if ui.button("Close").clicked() {
                    app.dotenv_import_open = false;
                }
            });
        });
    }

    if app.env_diff_open && app.environments.len() > 1 {
        ui.add_space(6.0);
        card_frame(&pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ENVIRONMENT DIFF MATRIX (Missing keys highlighted in rose)")
                        .size(11.5)
                        .strong()
                        .color(pal.accent_amber),
                );
                if ui.small_button("Close").clicked() {
                    app.env_diff_open = false;
                }
            });
            ui.separator();
            let matrix = bapu_core::developer_tools::environment_diff_matrix(&app.environments);
            egui::Grid::new("env_diff_grid").striped(true).spacing(vec2(14.0, 4.0)).show(ui, |ui| {
                ui.label(RichText::new("VARIABLE").strong().size(11.0).color(pal.text_dim));
                for e in &app.environments {
                    ui.label(RichText::new(&e.name).strong().size(11.0).color(pal.accent_cyan));
                }
                ui.end_row();
                for (key, cells) in matrix {
                    ui.label(RichText::new(key).monospace().size(11.2).color(pal.text_main));
                    for cell in cells {
                        match cell {
                            Some((_, true)) => {
                                ui.label(RichText::new("•••••••• (keychain)").monospace().size(10.8).color(pal.accent_emerald));
                            }
                            Some((val, false)) => {
                                let short: String = val.chars().take(28).collect();
                                ui.label(RichText::new(short).monospace().size(10.8).color(pal.text_muted));
                            }
                            None => {
                                ui.label(RichText::new("MISSING").strong().size(10.5).color(pal.accent_rose));
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }

    ui.add_space(10.0);

    let mut changed = false;
    let mut toggle_reveal: Option<String> = None;
    let mut deleted_env_secrets: Vec<(String, String)> = Vec::new();
    let mut deleted_global_secrets: Vec<String> = Vec::new();

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame(&pal).show(ui, |ui| {
            ui.label(
                RichText::new(format!("ACTIVE ENVIRONMENT VARIABLES ({env_name})"))
                    .size(11.5)
                    .strong()
                    .color(pal.accent_cyan),
            );
            ui.separator();
            if let Some(env) = app.environments.get_mut(app.active_env_index) {
                let env_id = env.id.clone();
                let mut cleared = Vec::new();
                if render_secret_rows(
                    ui,
                    &pal,
                    &mut env.variables,
                    &app.revealed_secrets,
                    &mut toggle_reveal,
                    &mut cleared,
                ) {
                    changed = true;
                }
                for key in cleared {
                    deleted_env_secrets.push((env_id.clone(), key));
                }
            }
        });

        ui.add_space(10.0);

        card_frame(&pal).show(ui, |ui| {
            ui.label(
                RichText::new("GLOBAL WORKSPACE VARIABLES (Shared Across All Environments)")
                    .size(11.5)
                    .strong()
                    .color(pal.accent_violet),
            );
            ui.separator();
            if render_secret_rows(
                ui,
                &pal,
                &mut app.globals,
                &app.revealed_secrets,
                &mut toggle_reveal,
                &mut deleted_global_secrets,
            ) {
                changed = true;
            }
        });
    });

    for (env_id, key) in deleted_env_secrets {
        app.storage.delete_env_var_secret(&env_id, &key);
    }
    for key in deleted_global_secrets {
        app.storage.delete_global_secret(&key);
    }
    if let Some(id) = toggle_reveal {
        if !app.revealed_secrets.remove(&id) {
            app.revealed_secrets.insert(id);
        }
    }
    if changed {
        app.persist();
    }
}

fn render_secret_rows(
    ui: &mut egui::Ui,
    pal: &crate::ui::theme::Palette,
    vars: &mut Vec<KeyValuePair>,
    revealed: &std::collections::HashSet<String>,
    toggle_reveal: &mut Option<String>,
    cleared_secret_keys: &mut Vec<String>,
) -> bool {
    let mut changed = false;
    let mut remove_idx = None;

    if vars.is_empty() {
        ui.label(RichText::new("No variables defined.").color(pal.text_dim));
        return false;
    }

    for (i, v) in vars.iter_mut().enumerate() {
        let is_secret = v.is_secret.unwrap_or(false);
        let is_revealed = revealed.contains(&v.id);

        ui.horizontal(|ui| {
            if ui.checkbox(&mut v.enabled, "").changed() {
                changed = true;
            }
            if ui
                .add(
                    egui::TextEdit::singleline(&mut v.key)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("VARIABLE_NAME")
                        .desired_width(215.0),
                )
                .changed()
            {
                changed = true;
            }

            let val_w = (ui.available_width() - 185.0).max(140.0);
            let val_edit = egui::TextEdit::singleline(&mut v.value)
                .font(egui::TextStyle::Monospace)
                .password(is_secret && !is_revealed)
                .hint_text(if is_secret { "••••••••••••" } else { "value" })
                .desired_width(val_w);
            if ui.add(val_edit).changed() {
                changed = true;
            }

            if is_secret && ui.small_button(if is_revealed { "Hide" } else { "Show" }).clicked() {
                *toggle_reveal = Some(v.id.clone());
            }

            let mut sec_flag = is_secret;
            if ui.checkbox(&mut sec_flag, "Secret").changed() {
                if !sec_flag {
                    cleared_secret_keys.push(v.key.clone());
                }
                v.is_secret = Some(sec_flag);
                changed = true;
            }

            if ui
                .add(
                    egui::Button::new(RichText::new("×").color(pal.text_dim))
                        .min_size(vec2(24.0, 24.0)),
                )
                .clicked()
            {
                remove_idx = Some(i);
            }
        });
        ui.add_space(2.0);
    }

    if let Some(i) = remove_idx {
        let removed = vars.remove(i);
        if removed.is_secret.unwrap_or(false) {
            cleared_secret_keys.push(removed.key);
        }
        changed = true;
    }
    changed
}
