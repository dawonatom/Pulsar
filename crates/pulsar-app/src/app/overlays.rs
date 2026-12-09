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

    /// Confirmación para importar un `.pws` (propio o compartido por otra persona).
    pub(crate) fn import_modal(&mut self, ctx: &egui::Context) {
        let Some((path, m)) = self.pending_import.clone() else {
            return;
        };
        let mut decision = None;
        egui::Window::new(tr("pws.import_title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(380.0);
                let name = if m.title.is_empty() {
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                } else {
                    m.title.clone()
                };
                ui.label(crate::i18n::tr_args(
                    "pws.import_body",
                    &[
                        ("n0", name),
                        ("n1", m.pages.to_string()),
                        ("n2", m.databases.to_string()),
                        ("n3", m.assets.to_string()),
                    ],
                ));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(tr("pws.import_btn")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(tr("pws.cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        let Some(go) = decision else { return };
        self.pending_import = None;
        if !go {
            return;
        }
        self.save(true);
        match pulsar_core::pws::import_bundle(&mut self.ws, &path) {
            Ok(r) => {
                self.save(true);
                if let Some(id) = r.first {
                    self.go(Route::Note(id));
                }
            }
            Err(e) => self.save_error = Some(format!("{}: {e}", path.display())),
        }
    }
}
