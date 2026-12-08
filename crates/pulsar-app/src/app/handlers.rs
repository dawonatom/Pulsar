use crate::*;

impl App {
    pub(crate) fn handle_sidebar(&mut self, events: Vec<Ev>) {
        for e in events {
            match e {
                Ev::Go(r) => self.go(r),
                Ev::Search => self.quick = Some(search::Quick::default()),
                Ev::NewPage(parent) => self.new_page(parent),
                Ev::NewDatabase => self.new_database(),
                Ev::Toggle(id) => {
                    if let Some(n) = self.ws.notes.get_mut(&id) {
                        n.expanded = !n.expanded;
                        self.ws.touch_note(id);
                    }
                }
                Ev::Favorite(id) => {
                    if let Some(n) = self.ws.notes.get_mut(&id) {
                        n.favorite = !n.favorite;
                        self.ws.touch_note(id);
                    }
                }
                Ev::Duplicate(id) => {
                    if let Some(new) = self.ws.duplicate_note(id) {
                        self.go(Route::Note(new));
                    }
                }
                Ev::Trash(id) => self.trash(id),
                Ev::Move(id, parent) => {
                    self.ws.move_note(id, parent);
                }
                Ev::Player(cmd) => {
                    if let Some(b) = &self.ytm {
                        b.send(cmd);
                    }
                }
                Ev::OpenPlayer => self.player_open = !self.player_open,
                Ev::OpenSettings => self.settings_tab = Some(self.settings_tab.unwrap_or_default()),
                Ev::OpenRow(db, row) => self.db_ui.open_row = Some((db, row)),
                Ev::DismissNotices(keys) => {
                    // Las notificaciones de la IA se borran; las demás se recuerdan como descartadas.
                    let (ai, keys): (Vec<String>, Vec<String>) =
                        keys.into_iter().partition(|k| k.starts_with("ai:"));
                    if !ai.is_empty() {
                        let ids: Vec<String> = ai
                            .iter()
                            .filter_map(|k| k.strip_prefix("ai:").map(str::to_string))
                            .collect();
                        let _ = self.ws.dismiss_notices(&ids);
                    }
                    let d = &mut self.ws.settings.dismissed_notices;
                    d.extend(keys);
                    // Se conservan los 500 más recientes.
                    let extra = d.len().saturating_sub(500);
                    d.drain(..extra);
                    self.ws.mark_meta();
                }
                Ev::PeekSidebar => {
                    if self.peek_armed {
                        self.float_sidebar = true;
                    }
                }
                Ev::HideSidebar | Ev::ShowSidebar => {
                    self.float_sidebar = false;
                    self.peek_armed = false;
                    self.ws.settings.sidebar_hidden = matches!(e, Ev::HideSidebar);
                    self.ws.mark_meta();
                }
            }
        }
    }

    pub(crate) fn handle_page(&mut self, ctx: &egui::Context, actions: Vec<page::PageAction>) {
        use page::PageAction as A;
        for a in actions {
            match a {
                A::Open(id) => self.go(Route::Note(id)),
                A::Home => self.go(Route::Dashboard),
                A::CoverUrl(id, url) => self.download_cover(ctx, id, url),
                A::NewChild(id) => self.new_page(Some(id)),
                A::Duplicate(id) => {
                    if let Some(new) = self.ws.duplicate_note(id) {
                        self.go(Route::Note(new));
                    }
                }
                A::Trash(id) => self.trash(id),
                A::Restore(id) => self.ws.restore_note(id),
                A::DeleteForever(id) => {
                    self.ws.delete_note_forever(id);
                    self.route = Route::Trash;
                }
                A::MoveTo(id, parent) => {
                    self.ws.move_note(id, parent);
                }
                A::PickCover(id) => {
                    if let Some(name) = self.pick_image()
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        n.cover = Some(Cover::Image(name));
                        n.cover_pos = 0.5;
                        n.cover_zoom = 1.0;
                        self.ws.touch_note(id);
                    }
                }
                A::DbChanged(db) => self.ws.mark_db(db),
                A::Editor(note, ea) => match ea {
                    editor::Action::OpenNote(id) => self.go(Route::Note(id)),
                    editor::Action::OpenDb(id) => self.go(Route::Database(id)),
                    editor::Action::NewSubpage(block) => {
                        let child = self.ws.create_note(Some(note));
                        if let Some(n) = self.ws.notes.get_mut(&child) {
                            n.title = tr("main.new_page").into();
                        }
                        self.with_block(note, block, |b| b.target = Some(child));
                    }
                    editor::Action::NewDatabase(block) => {
                        let db = self.ws.create_database(tr("main.new_database"));
                        self.with_block(note, block, |b| b.target = Some(db));
                    }
                    editor::Action::PickImage(block) => {
                        if let Some(name) = self.pick_image() {
                            self.with_block(note, block, |b| b.src = name);
                        }
                    }
                    editor::Action::RunButton(block) => {
                        self.btn_run(BtnTarget::NoteBlock { note, block }, None, 0);
                    }
                    editor::Action::EditButton(block) => {
                        self.btn_edit = Some(BtnTarget::NoteBlock { note, block });
                    }
                },
            }
        }
    }

    /// Peticiones de las bases de datos que necesitan diálogos o el sistema.
    pub(crate) fn db_requests(&mut self) {
        // Fila 0 = banner de la propia base de datos.
        if let Some((d, 0)) = self.db_ui.pick_cover
            && let Some(name) = self.pick_image()
            && let Some(db) = self.ws.databases.get_mut(&d)
        {
            db.cover = Some(Cover::Image(name));
            self.ws.mark_db(d);
        }
        if matches!(self.db_ui.pick_cover, Some((_, 0))) {
            self.db_ui.pick_cover = None;
        }
        if let Some((d, r)) = self.db_ui.pick_cover.take()
            && let Some(name) = self.pick_image()
            && let Some(row) = self
                .ws
                .databases
                .get_mut(&d)
                .and_then(|db| db.rows.iter_mut().find(|x| x.id == r))
        {
            row.cover = Some(Cover::Image(name));
            row.touch();
            self.ws.mark_db(d);
        }
        if let Some((d, r, c)) = self.db_ui.pick_files.take()
            && let Some(paths) = rfd::FileDialog::new()
                .set_title(tr("main.add_files"))
                .pick_files()
        {
            let names: Vec<String> = paths
                .iter()
                .filter_map(|p| self.ws.import_file(p).ok())
                .collect();
            if let Some(row) = self
                .ws
                .databases
                .get_mut(&d)
                .and_then(|db| db.rows.iter_mut().find(|x| x.id == r))
            {
                row.tags_mut(c).extend(names);
                row.touch();
                self.ws.mark_db(d);
            }
        }
        if let Some((d, r, c)) = self.db_ui.button_press.take() {
            self.btn_run(BtnTarget::Column { db: d, col: c }, Some(r), 0);
        }
        for (src, row, col, target, title) in std::mem::take(&mut self.db_ui.rel_create) {
            let new_id = self.ws.databases.get_mut(&target).map(|db| {
                let mut r = Row::new();
                if let Some(c0) = db.columns.first().map(|c| c.id) {
                    *r.text_mut(c0) = title;
                }
                let id = r.id;
                db.rows.push(r);
                db.ensure_seqs();
                id
            });
            if let Some(id) = new_id {
                self.ws.mark_db(target);
                let limit = self
                    .ws
                    .databases
                    .get(&src)
                    .and_then(|d| d.column(col))
                    .map_or(0, |c| c.rel_limit);
                if let Some(r) = self
                    .ws
                    .databases
                    .get_mut(&src)
                    .and_then(|db| db.rows.iter_mut().find(|x| x.id == row))
                {
                    if limit > 0 {
                        r.tags_mut(col).clear();
                    }
                    r.tags_mut(col).push(id.to_string());
                    r.touch();
                    self.ws.mark_db(src);
                }
            }
        }
        if let Some(path) = self.db_ui.open_path.take() {
            if path.exists() {
                let _ = std::process::Command::new("explorer").arg(&path).spawn();
            } else {
                self.save_error = Some(crate::i18n::tr_args(
                    "main.file_not_found",
                    &[("n0", (path.display()).to_string())],
                ));
            }
        }
    }

    /// Archivos arrastrados a la ventana y PDF pedidos desde las tarjetas.
    pub(crate) fn handle_files(&mut self, ctx: &egui::Context) {
        if let Some(p) = files::take_pdf() {
            let from = match self.route {
                Route::Note(id) => self
                    .ws
                    .notes
                    .get(&id)
                    .map(|n| n.display_title().to_string()),
                _ => None,
            };
            self.pdf = Some((p, from));
        }
        let page = match self.route {
            Route::Note(id) if self.pdf.is_none() => Some(id),
            _ => None,
        };
        files::hover_overlay(ctx, page.is_some());
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        let Some(id) = page else { return };
        if dropped.is_empty() {
            return;
        }
        let new = files::blocks_for(&self.ws, &dropped);
        if new.is_empty() {
            return;
        }
        if let Some(n) = self.ws.notes.get_mut(&id) {
            let at = match n.blocks.last() {
                Some(b) if b.kind == pulsar_core::BlockKind::Paragraph && b.text.is_empty() => {
                    n.blocks.len() - 1
                }
                _ => n.blocks.len(),
            };
            n.blocks.splice(at..at, new);
            self.ws.touch_note(id);
        }
    }

    /// Descarga una imagen de portada en segundo plano; al llegar se guarda en assets/.
    pub(crate) fn download_cover(&mut self, ctx: &egui::Context, id: Id, url: String) {
        if !self.pending_covers.insert(id) {
            return;
        }
        let sink = self.downloads.clone();
        let ctx = ctx.clone();
        ehttp::fetch(ehttp::Request::get(url), move |res| {
            let r = match res {
                Ok(resp) if resp.ok => Ok(resp.bytes),
                Ok(resp) => Err(format!("HTTP {}", resp.status)),
                Err(e) => Err(e),
            };
            sink.lock().unwrap().push((id, r));
            ctx.request_repaint();
        });
    }

    pub(crate) fn finish_downloads(&mut self) {
        let done: Vec<_> = std::mem::take(&mut *self.downloads.lock().unwrap());
        for (id, r) in done {
            self.pending_covers.remove(&id);
            let saved = r.and_then(|bytes| {
                let ext = match image::guess_format(&bytes) {
                    Ok(image::ImageFormat::Png) => "png",
                    Ok(image::ImageFormat::WebP) => "webp",
                    Ok(image::ImageFormat::Gif) => "gif",
                    Ok(image::ImageFormat::Jpeg) => "jpg",
                    _ => return Err(tr("main.the_link_is_not_an").to_string()),
                };
                self.ws
                    .import_asset_bytes(&bytes, ext)
                    .map_err(|e| e.to_string())
            });
            match saved {
                Ok(name) => {
                    if let Some(n) = self.ws.notes.get_mut(&id) {
                        n.cover = Some(Cover::Image(name));
                        n.cover_pos = 0.5;
                        n.cover_zoom = 1.0;
                        self.ws.touch_note(id);
                    }
                }
                Err(e) => {
                    self.save_error = Some(crate::i18n::tr_args(
                        "main.could_not_download_the_cover",
                        &[("e", e.to_string())],
                    ))
                }
            }
        }
    }

    pub(crate) fn pick_image(&self) -> Option<String> {
        log::info!("Eligiendo imagen…");
        let Some(path) = rfd::FileDialog::new()
            .add_filter(tr("main.images"), &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file()
        else {
            log::info!("Selector de imagen cerrado sin elegir archivo");
            return None;
        };
        match self.ws.import_asset(&path) {
            Ok(name) => Some(name),
            Err(e) => {
                log::error!("No se pudo importar la imagen {}: {e}", path.display());
                None
            }
        }
    }
}
