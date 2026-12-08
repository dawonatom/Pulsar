//! Sección «MCP» de Ajustes: activar el acceso de una IA, conectarla y limitar lo que ve.
//! Todo lo relacionado con el MCP vive aquí; no cambia nada en el resto de la interfaz.

use crate::i18n::tr;
use crate::settings::{Out, divider, group, heading, row, switch};
use crate::theme::{self, pal};
use eframe::egui::{self, RichText, Stroke, Ui};
use pulsar_core::{Id, Workspace};
use std::path::PathBuf;

/// Programa servidor junto a la aplicación (`pulsar-mcp.exe` en el mismo directorio).
fn server_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "pulsar-mcp.exe"
    } else {
        "pulsar-mcp"
    };
    Some(exe.parent()?.join(name))
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// Argumentos extra: la carpeta de datos solo si no es la de por defecto.
fn extra_args(root: &std::path::Path) -> Vec<String> {
    if root == Workspace::default_dir() {
        vec![]
    } else {
        vec!["--dir".into(), root.display().to_string()]
    }
}

fn config_json(server: &str, args: &[String]) -> String {
    let args: Vec<String> = args.iter().map(|a| json_str(a)).collect();
    format!(
        "{{\n  \"mcpServers\": {{\n    \"pulsar\": {{\n      \"command\": {},\n      \"args\": [{}]\n    }}\n  }}\n}}",
        json_str(server),
        args.join(", ")
    )
}

fn claude_cmd(server: &str, args: &[String]) -> String {
    let mut s = format!("claude mcp add pulsar -- \"{server}\"");
    for a in args {
        s.push_str(&format!(" \"{a}\""));
    }
    s
}

/// Chips con una «×» para quitar y un selector para añadir. `items` = (id, texto) elegibles.
fn picker(
    ui: &mut Ui,
    salt: &str,
    current: &mut Vec<Id>,
    label_of: &dyn Fn(Id) -> String,
    items: &[(Id, String)],
) -> bool {
    let p = pal();
    let mut changed = false;
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        if current.is_empty() {
            ui.label(
                RichText::new(tr("settings.mcp_none"))
                    .size(12.5)
                    .color(p.faint),
            );
        }
        for (i, id) in current.iter().enumerate() {
            egui::Frame::new()
                .fill(p.hover)
                .corner_radius(6)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new(label_of(*id)).size(12.5));
                        if ui
                            .add(
                                egui::Button::new(RichText::new("×").size(13.0).color(p.muted))
                                    .frame(false),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                });
        }
    });
    if let Some(i) = remove {
        current.remove(i);
        changed = true;
    }
    ui.add_space(4.0);
    let mut picked = None;
    egui::ComboBox::from_id_salt(("mcp-pick", salt))
        .selected_text(tr("settings.mcp_add"))
        .width(320.0)
        .height(280.0)
        .show_ui(ui, |ui| {
            for (id, text) in items.iter().filter(|(id, _)| !current.contains(id)) {
                if ui.selectable_label(false, text).clicked() {
                    picked = Some(*id);
                }
            }
        });
    if let Some(id) = picked {
        current.push(id);
        changed = true;
    }
    changed
}

pub fn tab(ui: &mut Ui, ws: &mut Workspace, out: &mut Out) {
    let p = pal();
    heading(ui, tr("settings.mcp"), tr("settings.mcp_sub"));

    group(ui, tr("settings.mcp_connection"));
    let mut on = ws.settings.mcp.enabled;
    row(
        ui,
        tr("settings.mcp_enable"),
        tr("settings.mcp_enable_desc"),
        |ui| {
            if switch(ui, &mut on) {
                out.changed = true;
            }
        },
    );
    ws.settings.mcp.enabled = on;
    let mut ro = ws.settings.mcp.read_only;
    row(
        ui,
        tr("settings.mcp_readonly"),
        tr("settings.mcp_readonly_desc"),
        |ui| {
            if switch(ui, &mut ro) {
                out.changed = true;
            }
        },
    );
    ws.settings.mcp.read_only = ro;
    let mut nt = ws.settings.mcp.notify;
    row(
        ui,
        tr("settings.mcp_notify"),
        tr("settings.mcp_notify_desc"),
        |ui| {
            if switch(ui, &mut nt) {
                out.changed = true;
            }
        },
    );
    ws.settings.mcp.notify = nt;

    group(ui, tr("settings.mcp_connect"));
    ui.label(
        RichText::new(tr("settings.mcp_connect_desc"))
            .size(12.5)
            .color(p.muted),
    );
    ui.add_space(8.0);
    match server_path().filter(|s| s.exists()) {
        Some(server) => {
            let server = server.display().to_string();
            let args = extra_args(&ws.root);
            let cfg = config_json(&server, &args);
            egui::Frame::new()
                .fill(p.code_bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(&cfg).size(12.0).monospace()).wrap());
                });
            ui.add_space(8.0);
            let key = egui::Id::new("mcp-copied");
            ui.horizontal(|ui| {
                if theme::outline_button(
                    ui,
                    Some(crate::icons::copy()),
                    tr("settings.mcp_copy_config"),
                )
                .clicked()
                {
                    ui.ctx().copy_text(cfg.clone());
                    ui.data_mut(|d| d.insert_temp(key, ui.input(|i| i.time)));
                }
                if theme::outline_button(
                    ui,
                    Some(crate::icons::copy()),
                    tr("settings.mcp_copy_cmd"),
                )
                .clicked()
                {
                    ui.ctx().copy_text(claude_cmd(&server, &args));
                    ui.data_mut(|d| d.insert_temp(key, ui.input(|i| i.time)));
                }
                let at: Option<f64> = ui.data(|d| d.get_temp(key));
                if let Some(at) = at
                    && ui.input(|i| i.time) - at < 2.0
                {
                    ui.label(
                        RichText::new(tr("settings.mcp_copied"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                }
            });
        }
        None => {
            ui.label(
                RichText::new(tr("settings.mcp_missing"))
                    .size(12.5)
                    .color(p.danger),
            );
        }
    }

    group(ui, tr("settings.mcp_privacy"));
    // Elegibles: todas las páginas (no en la papelera) y bases de datos.
    let mut targets: Vec<(Id, String)> = ws
        .notes
        .values()
        .filter(|n| !n.trashed)
        .map(|n| (n.id, format!("📄 {}", n.display_title())))
        .collect();
    targets.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    let mut dbs: Vec<(Id, String)> = ws
        .databases
        .values()
        .map(|d| (d.id, format!("🗃 {}", d.display_name())))
        .collect();
    dbs.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    targets.extend(dbs);
    let mut cols: Vec<(Id, String)> = vec![];
    for d in ws.databases.values() {
        for c in &d.columns {
            cols.push((c.id, format!("{} · {}", d.display_name(), c.name)));
        }
    }
    cols.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));

    let label_t = |id: Id| -> String {
        targets
            .iter()
            .find(|t| t.0 == id)
            .map(|t| t.1.clone())
            .unwrap_or_else(|| "—".into())
    };
    let label_c = |id: Id| -> String {
        cols.iter()
            .find(|t| t.0 == id)
            .map(|t| t.1.clone())
            .unwrap_or_else(|| "—".into())
    };

    let mut mcp = ws.settings.mcp.clone();
    ui.label(
        RichText::new(tr("settings.mcp_hidden"))
            .size(14.0)
            .family(theme::semibold()),
    );
    ui.label(
        RichText::new(tr("settings.mcp_hidden_desc"))
            .size(12.5)
            .color(p.muted),
    );
    ui.add_space(6.0);
    out.changed |= picker(ui, "hidden", &mut mcp.hidden, &label_t, &targets);
    ui.add_space(14.0);
    ui.label(
        RichText::new(tr("settings.mcp_locked_cols"))
            .size(14.0)
            .family(theme::semibold()),
    );
    ui.label(
        RichText::new(tr("settings.mcp_locked_cols_desc"))
            .size(12.5)
            .color(p.muted),
    );
    ui.add_space(6.0);
    out.changed |= picker(ui, "locked", &mut mcp.locked_cols, &label_c, &cols);
    ui.add_space(14.0);
    ui.label(
        RichText::new(tr("settings.mcp_hidden_cols"))
            .size(14.0)
            .family(theme::semibold()),
    );
    ui.label(
        RichText::new(tr("settings.mcp_hidden_cols_desc"))
            .size(12.5)
            .color(p.muted),
    );
    ui.add_space(6.0);
    out.changed |= picker(ui, "hidcols", &mut mcp.hidden_cols, &label_c, &cols);
    ws.settings.mcp = mcp;

    group(ui, tr("settings.mcp_history"));
    ui.label(
        RichText::new(tr("settings.mcp_history_desc"))
            .size(12.5)
            .color(p.muted),
    );
    ui.add_space(8.0);
    if theme::outline_button(
        ui,
        Some(crate::icons::external()),
        tr("settings.open_folder"),
    )
    .clicked()
    {
        out.open_folder = Some(ws.root.join("history"));
    }
    ui.add_space(8.0);
    divider(ui);
}
