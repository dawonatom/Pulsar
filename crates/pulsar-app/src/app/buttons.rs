use crate::*;

impl App {
    /// Configuración del botón al que apunta `t`.
    pub(crate) fn btn_cfg(&mut self, t: &BtnTarget) -> Option<&mut ButtonCfg> {
        match *t {
            BtnTarget::NoteBlock { note, block } => self
                .ws
                .notes
                .get_mut(&note)?
                .blocks
                .iter_mut()
                .find(|b| b.id == block)
                .map(|b| &mut **b.button.get_or_insert_with(Default::default)),
            BtnTarget::RowBlock { db, row, block } => self
                .ws
                .databases
                .get_mut(&db)?
                .rows
                .iter_mut()
                .find(|r| r.id == row)?
                .blocks
                .iter_mut()
                .find(|b| b.id == block)
                .map(|b| &mut **b.button.get_or_insert_with(Default::default)),
            BtnTarget::Column { db, col } => self
                .ws
                .databases
                .get_mut(&db)?
                .columns
                .iter_mut()
                .find(|c| c.id == col)
                .map(|c| c.button.get_or_insert_with(Default::default)),
        }
    }

    /// Marca como modificado lo que contiene el botón `t`.
    pub(crate) fn btn_touch(&mut self, t: &BtnTarget) {
        match *t {
            BtnTarget::NoteBlock { note, .. } => self.ws.touch_note(note),
            BtnTarget::RowBlock { db, .. } | BtnTarget::Column { db, .. } => self.ws.mark_db(db),
        }
    }

    /// Ejecuta los pasos del botón desde el paso `from`.
    pub(crate) fn btn_run(&mut self, t: BtnTarget, row: Option<Id>, from: usize) {
        let Some(cfg) = self.btn_cfg(&t).map(|c| c.clone()) else {
            return;
        };
        let mut ctx = pulsar_core::RunCtx {
            me: pulsar_core::user_name(),
            ..Default::default()
        };
        match t {
            BtnTarget::NoteBlock { note, block } => {
                let at = self
                    .ws
                    .notes
                    .get(&note)
                    .and_then(|n| n.blocks.iter().position(|b| b.id == block));
                ctx.note = at.map(|a| (note, a));
            }
            BtnTarget::RowBlock { db, .. } | BtnTarget::Column { db, .. } => {
                ctx.row = row.map(|r| (db, r));
            }
        }
        let out = self.ws.run_button(&cfg, &ctx, from);
        if let Some((text, next)) = out.confirm {
            self.btn_confirm = Some(BtnConfirm {
                target: t,
                row,
                text,
                next,
            });
            return;
        }
        match out.open {
            Some((pulsar_core::Open::Note(id), _)) => self.go(Route::Note(id)),
            Some((pulsar_core::Open::Row(d, r), full)) => {
                if full {
                    self.go(Route::Database(d));
                }
                self.db_ui.open_row = Some((d, r));
            }
            None => {}
        }
        if let Some(u) = out.url {
            let u = if u.contains("://") {
                u
            } else {
                format!("https://{u}")
            };
            self.open_url = Some(u);
        }
    }

    /// Ventana de configuración de un botón y diálogo de confirmación.
    pub(crate) fn button_windows(&mut self, ctx: &egui::Context) {
        if let Some(u) = self.open_url.take() {
            ctx.open_url(egui::OpenUrl::new_tab(u));
        }
        // Clic en un enlace interno del texto (`pulsar:note/ID` o `pulsar:db/ID`).
        if let Some(u) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("nav-link"))) {
            let t = u.trim_start_matches("pulsar:");
            if let Some((k, id)) = t.split_once('/')
                && let Ok(id) = id.parse::<u64>()
            {
                match k {
                    "note" if self.ws.notes.contains_key(&id) => self.go(Route::Note(id)),
                    "db" if self.ws.databases.contains_key(&id) => self.go(Route::Database(id)),
                    _ => {}
                }
            }
        }
        // Una propiedad Botón pide su configuración desde el menú de la columna.
        if let Some(col) = ctx.data_mut(|d| d.remove_temp::<Id>(egui::Id::new("btn-edit-req")))
            && let Some(db) = self
                .ws
                .databases
                .values()
                .find(|d| d.column(col).is_some())
                .map(|d| d.id)
        {
            self.btn_edit = Some(BtnTarget::Column { db, col });
        }
        if let Some(t) = self.btn_edit.clone() {
            let Some(mut cfg) = self.btn_cfg(&t).map(|c| c.clone()) else {
                self.btn_edit = None;
                return;
            };
            let env = button_ui::Env {
                ws: &self.ws,
                has_row: matches!(t, BtnTarget::Column { .. } | BtnTarget::RowBlock { .. }),
                can_insert: matches!(t, BtnTarget::NoteBlock { .. }),
            };
            let (open, changed) = button_ui::window(ctx, &env, &mut cfg);
            if changed {
                let label = cfg.label.clone();
                if let Some(c) = self.btn_cfg(&t) {
                    *c = cfg;
                }
                // El bloque muestra el nombre del botón.
                if let BtnTarget::NoteBlock { note, block } = t {
                    self.with_block(note, block, |b| b.text = label);
                } else {
                    self.btn_touch(&t);
                }
            }
            if !open {
                self.btn_edit = None;
            }
        }
        if let Some(c) = self.btn_confirm.take() {
            match button_ui::confirm_dialog(ctx, &c.text) {
                Some(true) => self.btn_run(c.target, c.row, c.next),
                Some(false) => {}
                None => self.btn_confirm = Some(c),
            }
        }
    }

    pub(crate) fn with_block(&mut self, note: Id, block: Id, f: impl FnOnce(&mut Block)) {
        if let Some(b) = self
            .ws
            .notes
            .get_mut(&note)
            .and_then(|n| n.blocks.iter_mut().find(|b| b.id == block))
        {
            f(b);
            self.ws.touch_note(note);
        }
    }

    /// Acciones del editor dentro de la página de una fila de base de datos.
    pub(crate) fn row_action(&mut self, db: Id, row: Id, a: editor::Action) {
        let set = |ws: &mut Workspace, block: Id, f: &mut dyn FnMut(&mut Block)| {
            if let Some(b) = ws
                .databases
                .get_mut(&db)
                .and_then(|d| d.rows.iter_mut().find(|r| r.id == row))
                .and_then(|r| r.blocks.iter_mut().find(|b| b.id == block))
            {
                f(b);
                ws.mark_db(db);
            }
        };
        match a {
            editor::Action::OpenNote(id) => {
                self.db_ui.open_row = None;
                self.go(Route::Note(id));
            }
            editor::Action::OpenDb(id) => {
                self.db_ui.open_row = None;
                self.go(Route::Database(id));
            }
            editor::Action::NewSubpage(block) => {
                let child = self.ws.create_note(None);
                if let Some(n) = self.ws.notes.get_mut(&child) {
                    n.title = tr("main.new_page").into();
                }
                set(&mut self.ws, block, &mut |b| b.target = Some(child));
            }
            editor::Action::NewDatabase(block) => {
                let new = self.ws.create_database(tr("main.new_database"));
                set(&mut self.ws, block, &mut |b| b.target = Some(new));
            }
            editor::Action::PickImage(block) => {
                if let Some(name) = self.pick_image() {
                    set(&mut self.ws, block, &mut |b| b.src = name.clone());
                }
            }
            editor::Action::RunButton(block) => {
                self.btn_run(BtnTarget::RowBlock { db, row, block }, Some(row), 0);
            }
            editor::Action::EditButton(block) => {
                self.btn_edit = Some(BtnTarget::RowBlock { db, row, block });
            }
        }
    }
}
