use crate::*;

impl App {
    pub(crate) fn quick_switcher(&mut self, ctx: &egui::Context) {
        let Some(q) = &mut self.quick else { return };
        match search::show(ctx, &self.ws, q, &self.db_ui.asset_dir) {
            search::Out::Keep => {}
            search::Out::Close => self.quick = None,
            search::Out::Open(hit) => {
                self.quick = None;
                match hit {
                    search::Hit::Note(id) => self.go(Route::Note(id)),
                    search::Hit::Db(id) => self.go(Route::Database(id)),
                    // Las filas se abren como página flotante, sin salir de donde estás.
                    search::Hit::Row(d, r) => self.db_ui.open_row = Some((d, r)),
                }
            }
            search::Out::Create(title) => {
                self.quick = None;
                self.new_page(None);
                if let Route::Note(id) = self.route
                    && let Some(n) = self.ws.notes.get_mut(&id)
                {
                    n.title = title;
                    self.ws.touch_note(id);
                }
            }
        }
    }

    /// Con la barra oculta, acercar el ratón al borde izquierdo asoma una barra flotante
    /// que se vuelve a esconder al salir de ella.
    pub(crate) fn floating_sidebar(&mut self, ctx: &egui::Context) {
        let p = theme::pal();
        let screen = ctx.screen_rect();
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let near_edge =
            pointer.is_some_and(|q| q.x <= screen.left() + 6.0 && q.y > screen.top() + 48.0);
        let blocked =
            self.quick.is_some() || self.settings_tab.is_some() || self.db_ui.open_row.is_some();
        if near_edge && !blocked {
            self.float_sidebar = true;
        }
        let dur = theme::anim_time(0.18);
        let t = if dur == 0.0 {
            if self.float_sidebar { 1.0 } else { 0.0 }
        } else {
            ctx.animate_bool_with_time(egui::Id::new("float-sidebar-anim"), self.float_sidebar, dur)
        };
        if t <= 0.0 {
            return;
        }
        // Curva suave: entra rápido y frena al final; se desliza poco y se funde.
        let e = egui::emath::easing::cubic_out(t);
        let w = 264.0;
        let top = 60.0;
        let h = (screen.height() - top - 14.0).max(200.0);
        let x = screen.left() + 8.0 - (1.0 - e) * 56.0;
        let area = egui::Area::new(egui::Id::new("float-sidebar"))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .constrain(false)
            .fixed_pos(egui::pos2(x, top))
            .show(ctx, |ui| {
                ui.multiply_opacity(e);
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(10)
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 28,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(60),
                    })
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.set_height(h);
                        sidebar::show(ui, &self.ws, &self.route, self.save_error.as_deref(), true)
                    })
                    .inner
            });
        let zone = area.response.rect.expand(28.0);
        let busy = ctx.memory(|m| m.any_popup_open()) || ctx.dragged_id().is_some();
        if self.float_sidebar
            && self.shot.is_none()
            && !near_edge
            && !busy
            && pointer.is_none_or(|q| !zone.contains(q))
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.float_sidebar = false;
        }
        if t < 1.0 {
            ctx.request_repaint();
        }
        self.handle_sidebar(area.inner);
    }

    pub(crate) fn confirm_modals(&mut self, ctx: &egui::Context) {
        let p = theme::pal();
        if let Some(id) = self.confirm_delete_db {
            let name = self
                .ws
                .databases
                .get(&id)
                .map(|d| d.display_name().to_string())
                .unwrap_or_default();
            let mut decision = None;
            let m = egui::Modal::new(egui::Id::new("confirm-db")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    RichText::new(crate::i18n::tr_args(
                        "main.delete",
                        &[("name", name.to_string())],
                    ))
                    .strong()
                    .size(17.0),
                );
                ui.label(tr("main.all_its_rows_will_be"));
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new(tr("main.delete_2")).color(p.danger))
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button(tr("main.cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
            if decision == Some(true) {
                self.ws.delete_database(id);
                if self.route == Route::Database(id) {
                    self.route = Route::Databases;
                }
            }
            if decision.is_some() || m.should_close() {
                self.confirm_delete_db = None;
            }
        }
        if self.confirm_empty_trash {
            let mut decision = None;
            let m = egui::Modal::new(egui::Id::new("confirm-trash")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    RichText::new(tr("main.empty_the_trash"))
                        .strong()
                        .size(17.0),
                );
                ui.label(tr("main.pages_are_deleted_forever"));
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new(tr("main.empty")).color(p.danger))
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button(tr("main.cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
            if decision == Some(true) {
                for id in self.ws.trash_roots() {
                    self.ws.delete_note_forever(id);
                }
            }
            if decision.is_some() || m.should_close() {
                self.confirm_empty_trash = false;
            }
        }
    }

    /// Importar un `.pws` (propio, compartido o plantilla), con vista previa de su contenido.
    pub(crate) fn import_modal(&mut self, ctx: &egui::Context) {
        use pulsar_core::pws::{self, ImportOpts, PwsError};
        let Some(mut d) = self.pending_import.take() else {
            return;
        };
        let p = crate::theme::pal();
        let mut unlock = false;
        let mut trust_it = None;
        let mut decision = None;
        if d.thumb.is_none()
            && let Some(img) = d
                .thumb_png
                .as_deref()
                .and_then(|b| image::load_from_memory(b).ok())
        {
            let rgba = img.to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                rgba.as_raw(),
            );
            d.thumb = Some(ctx.load_texture("pws-thumb", ci, Default::default()));
        }
        let trusted = pulsar_core::signing::load_trusted(&self.ws.root);
        egui::Window::new(tr("pws.import_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(420.0);
                let m = &d.manifest;
                let name = if m.title.is_empty() {
                    d.path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                } else {
                    m.title.clone()
                };
                ui.label(
                    egui::RichText::new(format!("{} {name}", m.icon))
                        .size(16.0)
                        .strong(),
                );
                if !m.description.is_empty() {
                    ui.label(egui::RichText::new(&m.description).color(p.muted));
                }
                ui.label(
                    egui::RichText::new(crate::i18n::tr_args(
                        "pws.import_counts",
                        &[
                            ("n1", m.pages.to_string()),
                            ("n2", m.databases.to_string()),
                            ("n3", m.assets.to_string()),
                        ],
                    ))
                    .size(12.5)
                    .color(p.faint),
                );
                if let Some(t) = &d.thumb {
                    ui.add_space(6.0);
                    ui.add(egui::Image::new(t).max_width(200.0).corner_radius(6.0));
                }
                ui.add_space(4.0);
                match &d.sig {
                    pws::SignStatus::Unsigned => {
                        ui.label(
                            egui::RichText::new(tr("pws.unsigned"))
                                .size(12.5)
                                .color(p.faint),
                        );
                    }
                    pws::SignStatus::Invalid => {
                        ui.label(egui::RichText::new(tr("pws.sig_invalid")).color(p.danger));
                    }
                    pws::SignStatus::Valid(author, fp) => {
                        let known = trusted.iter().any(|t| &t.fingerprint == fp);
                        ui.horizontal_wrapped(|ui| {
                            let key = if known {
                                "pws.sig_trusted"
                            } else {
                                "pws.sig_unknown"
                            };
                            ui.label(
                                egui::RichText::new(crate::i18n::tr_args(
                                    key,
                                    &[("n0", author.clone()), ("n1", fp.clone())],
                                ))
                                .size(12.5),
                            );
                            if !known && ui.small_button(tr("pws.trust")).clicked() {
                                trust_it = Some((fp.clone(), author.clone()));
                            }
                        });
                    }
                }
                ui.add_space(4.0);
                if !d.unlocked {
                    ui.label(tr("pws.locked"));
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut d.password)
                            .password(true)
                            .hint_text(tr("pws.password"))
                            .desired_width(f32::INFINITY),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        unlock = true;
                    }
                } else if !d.pages.is_empty() {
                    ui.label(
                        egui::RichText::new(tr("pws.choose_pages"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    let depth = |d: &ImportDraft, mut id: Id| -> usize {
                        let mut n = 0;
                        while let Some(par) = d
                            .pages
                            .iter()
                            .find(|(x, _)| x.id == id)
                            .and_then(|(x, _)| x.parent)
                            .filter(|p| d.pages.iter().any(|(x, _)| x.id == *p))
                        {
                            id = par;
                            n += 1;
                            if n > 16 {
                                break;
                            }
                        }
                        n
                    };
                    let rows: Vec<(Id, String, usize, bool)> = d
                        .pages
                        .iter()
                        .map(|(x, on)| {
                            (
                                x.id,
                                format!("{} {}", x.icon, x.title),
                                depth(&d, x.id),
                                *on,
                            )
                        })
                        .collect();
                    let mut toggle = None;
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for (id, label, lvl, on) in &rows {
                                ui.horizontal(|ui| {
                                    ui.add_space(*lvl as f32 * 18.0);
                                    let mut v = *on;
                                    if ui.checkbox(&mut v, label.as_str()).changed() {
                                        toggle = Some((*id, v));
                                    }
                                });
                            }
                        });
                    if let Some((id, v)) = toggle {
                        // Marcar o desmarcar una página arrastra a sus subpáginas.
                        let mut set = vec![id];
                        let mut i = 0;
                        while i < set.len() {
                            for (x, _) in &d.pages {
                                if x.parent == Some(set[i]) && !set.contains(&x.id) {
                                    set.push(x.id);
                                }
                            }
                            i += 1;
                        }
                        for (x, on) in &mut d.pages {
                            if set.contains(&x.id) {
                                *on = v;
                            }
                        }
                    }
                }
                if let Some(e) = &d.error {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(e).color(p.danger));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if !d.unlocked {
                        if ui.button(tr("pws.unlock")).clicked() {
                            unlock = true;
                        }
                    } else {
                        let any = d.pages.is_empty() || d.pages.iter().any(|(_, on)| *on);
                        if ui
                            .add_enabled(any, egui::Button::new(tr("pws.import_btn")))
                            .clicked()
                        {
                            decision = Some(true);
                        }
                    }
                    if ui.button(tr("pws.cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        if let Some((fp, name)) = trust_it {
            pulsar_core::signing::trust(&self.ws.root, &fp, &name);
        }
        if unlock {
            match pws::preview(&d.path, Some(&d.password)) {
                Ok(m) => {
                    d.pages = m.index.into_iter().map(|p| (p, true)).collect();
                    d.unlocked = true;
                    d.error = None;
                }
                Err(PwsError::BadPassword) => d.error = Some(tr("pws.bad_password").to_string()),
                Err(e) => d.error = Some(e.to_string()),
            }
        }
        match decision {
            Some(false) => {}
            Some(true) => {
                self.save(true);
                let selected: std::collections::HashSet<Id> = d
                    .pages
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(p, _)| p.id)
                    .collect();
                let all = d.pages.iter().all(|(_, on)| *on);
                let opts = ImportOpts {
                    password: d
                        .unlocked
                        .then(|| d.password.clone())
                        .filter(|p| !p.is_empty()),
                    only: (!all && !d.pages.is_empty()).then_some(selected),
                };
                match pws::import_bundle(&mut self.ws, &d.path, &opts) {
                    Ok(r) => {
                        self.save(true);
                        if let Some(id) = r.first {
                            self.go(Route::Note(id));
                        }
                    }
                    Err(e) => {
                        d.error = Some(e.to_string());
                        self.pending_import = Some(d);
                    }
                }
            }
            None => self.pending_import = Some(d),
        }
    }

    /// Opciones al exportar: descripción y contraseña (o descripción de una plantilla).
    pub(crate) fn export_modal(&mut self, ctx: &egui::Context) {
        use pulsar_core::pws::{self, ExportOpts};
        let Some(mut d) = self.pending_export.take() else {
            return;
        };
        let p = crate::theme::pal();
        let template = d.kind == "template";
        let mut decision = None;
        egui::Window::new(if template {
            tr("pws.template_title")
        } else {
            tr("pws.export_title")
        })
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(egui::RichText::new(&d.title).size(16.0).strong());
            ui.label(
                egui::RichText::new(d.path.display().to_string())
                    .size(12.0)
                    .color(p.faint),
            );
            ui.add_space(8.0);
            ui.label(tr("pws.description"));
            ui.add(
                egui::TextEdit::multiline(&mut d.description)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            if !template {
                ui.add_space(6.0);
                ui.checkbox(&mut d.protect, tr("pws.protect"));
                if d.protect {
                    ui.add(
                        egui::TextEdit::singleline(&mut d.password)
                            .password(true)
                            .hint_text(tr("pws.password"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.label(
                        egui::RichText::new(tr("pws.protect_note"))
                            .size(12.0)
                            .color(p.faint),
                    );
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let ok = !d.protect || !d.password.is_empty();
                if ui
                    .add_enabled(ok, egui::Button::new(tr("pws.export_btn")))
                    .clicked()
                {
                    decision = Some(true);
                }
                if ui.button(tr("pws.cancel")).clicked() {
                    decision = Some(false);
                }
            });
        });
        match decision {
            Some(true) => {
                self.save(true);
                let opts = ExportOpts {
                    password: (d.protect && !template).then(|| d.password.clone()),
                    kind: d.kind.clone(),
                    description: d.description.trim().to_string(),
                    sign: (d.sign && !d.protect).then(|| {
                        self.identity.clone().unwrap_or_else(|| {
                            pulsar_core::signing::Identity::load_or_create(&self.ws.root)
                        })
                    }),
                    thumbnail: d
                        .ids
                        .first()
                        .and_then(|i| self.ws.notes.get(i))
                        .and_then(crate::services::thumb::page_png),
                };
                if let Err(e) = pws::export_bundle(&self.ws, &d.ids, &d.path, &d.title, &opts) {
                    self.save_error = Some(e.to_string());
                }
            }
            Some(false) => {}
            None => self.pending_export = Some(d),
        }
    }
}
