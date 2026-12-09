use crate::*;

impl App {
    /// Modo captura (PULSAR_SHOT): prepara escenas de prueba, guarda la captura y cierra.
    pub(crate) fn shot_frame(&mut self, ctx: &egui::Context) {
        if matches!(&self.shot, Some((_, 0)))
            && std::env::var("PULSAR_ROUTE").as_deref() == Ok("import")
            && let Ok(f) = std::env::var("PULSAR_PWS")
        {
            if !std::path::Path::new(&f).exists()
                && let Some(id) = self.ws.root_order.first().copied()
            {
                let me = pulsar_core::signing::Identity::load_or_create(&self.ws.root);
                let opts = pulsar_core::pws::ExportOpts {
                    sign: Some(me),
                    thumbnail: self
                        .ws
                        .notes
                        .get(&id)
                        .and_then(crate::services::thumb::page_png),
                    ..Default::default()
                };
                let _ = pulsar_core::pws::export_bundle(
                    &self.ws,
                    &[id],
                    std::path::Path::new(&f),
                    "Demo",
                    &opts,
                );
            }
            self.begin_import(f.into());
        }
        if let Some((path, frame)) = &mut self.shot {
            *frame += 1;
            match std::env::var("PULSAR_ROUTE").as_deref() {
                // Base de ejemplo con propiedades de todos los tipos que tienen selector
                // (menús de cabecera y selectores de celda). Ver PULSAR_DRAG/PULSAR_CLICK.
                Ok("menus" | "menus:cal") if *frame == 1 => {
                    use pulsar_core::{Column, ColumnKind as CK, Row};
                    let classes = self.ws.create_database("Clases");
                    {
                        let db = self.ws.databases.get_mut(&classes).unwrap();
                        let t = db.title_col();
                        for n in [
                            "Calculo Integral",
                            "Computer Elements",
                            "Algebra Lineal",
                            "Korean",
                            "Biology",
                            "Physics",
                            "Maths",
                        ] {
                            let mut r = Row::new();
                            *r.text_mut(t) = n.into();
                            r.icon = "📒".into();
                            db.rows.push(r);
                        }
                        db.ensure_seqs();
                    }
                    let tasks = self.ws.create_database("Tareas");
                    let ids: Vec<_> = self.ws.databases[&classes]
                        .rows
                        .iter()
                        .map(|r| r.id)
                        .collect();
                    let db = self.ws.databases.get_mut(&tasks).unwrap();
                    let mut kind = Column::new("Tipo", CK::Select);
                    kind.options = vec![
                        pulsar_core::SelectOption {
                            name: "Exam".into(),
                            color: 8,
                        },
                        pulsar_core::SelectOption {
                            name: "Assignment".into(),
                            color: 0,
                        },
                    ];
                    let mut class = Column::new("Clase", CK::Relation);
                    class.relation = Some(classes);
                    let mut score = Column::new("Nota", CK::Number);
                    score.name = "Nota".into();
                    let mut fx = Column::new("Doble", CK::Formula);
                    fx.formula = "prop(\"Nota\") * 2".into();
                    let (kind_id, class_id, score_id, date_id, tags_id) = (
                        kind.id,
                        class.id,
                        score.id,
                        db.columns[3].id,
                        db.columns[2].id,
                    );
                    db.columns.extend([kind, class, score, fx]);
                    // Orden de las capturas: título, clase, tipo, fecha, estado, etiquetas…
                    let cols = std::mem::take(&mut db.columns);
                    let mut cols: Vec<Option<Column>> = cols.into_iter().map(Some).collect();
                    for i in [0usize, 5, 4, 3, 1, 2, 6, 7] {
                        if let Some(c) = cols[i].take() {
                            db.columns.push(c);
                        }
                    }
                    let t = db.title_col();
                    let today = chrono::Local::now().date_naive();
                    for (k, n) in ["Parcial 1", "Tarea semanal", "Informe de lab"]
                        .iter()
                        .enumerate()
                    {
                        let mut r = Row::new();
                        *r.text_mut(t) = (*n).into();
                        *r.text_mut(kind_id) = if k == 0 { "Exam" } else { "Assignment" }.into();
                        *r.text_mut(score_id) = format!("{}", 5 + k * 2);
                        *r.text_mut(date_id) =
                            format!("{}", today + chrono::Duration::days(k as i64 * 3));
                        r.tags_mut(class_id).push(ids[k].to_string());
                        r.tags_mut(tags_id).push("Clase".into());
                        db.rows.push(r);
                    }
                    db.ensure_seqs();
                    if let Some(c) = db.columns.iter_mut().find(|c| c.id == tags_id) {
                        c.options.push(pulsar_core::SelectOption {
                            name: "Clase".into(),
                            color: 5,
                        });
                    }
                    db.views[0].calcs.push((score_id, pulsar_core::Calc::Sum));
                    if let Ok(e) = std::env::var("PULSAR_ROWICON") {
                        let id = db.add_template();
                        let tc = db.title_col();
                        let t = db.templates.last_mut().unwrap();
                        t.icon = e;
                        t.cover = Some(pulsar_core::Cover::Gradient(3));
                        *t.text_mut(tc) = "Entrega de clase".into();
                        t.blocks
                            .push(pulsar_core::Block::new(pulsar_core::BlockKind::Paragraph));
                        t.blocks[0].text = "Objetivos de la sesión".into();
                        db.default_template = Some(id);
                        let id2 = db.add_template();
                        db.templates.last_mut().unwrap().icon = "📝".into();
                        *db.templates.last_mut().unwrap().text_mut(tc) = "Apuntes".into();
                        let _ = id2;
                    }
                    if let Ok(e) = std::env::var("PULSAR_COLICON") {
                        db.columns[1].icon = e;
                    }
                    if let Ok(v) = std::env::var("PULSAR_DATE") {
                        *db.rows[0].text_mut(date_id) = v;
                    }
                    if let Ok(scale) = std::env::var("PULSAR_TL") {
                        let today = chrono::Local::now()
                            .date_naive()
                            .format("%Y-%m-%d")
                            .to_string();
                        for (k, t) in ["09:30/%d 11:00", "13:00/%d 14:30", "16:00/%d 17:00"]
                            .iter()
                            .enumerate()
                        {
                            *db.rows[k].text_mut(date_id) =
                                format!("{today} {}", t.replace("%d", &today));
                        }
                        let mut v = pulsar_core::View::new(pulsar_core::ViewKind::Timeline);
                        v.date_col = Some(date_id);
                        self.db_ui.tl_scale.insert(v.id, u8::from(scale == "day"));
                        db.views.push(v);
                        db.active_view = db.views.len() - 1;
                    }
                    self.ws.mark_db(classes);
                    self.ws.mark_db(tasks);
                    // PULSAR_TPLMENU=menu abre el desplegable de plantillas; =edit edita la primera.
                    match std::env::var("PULSAR_TPLMENU").as_deref() {
                        Ok("menu") => ctx
                            .data_mut(|d| d.insert_temp(egui::Id::new(("tpl-menu", tasks)), true)),
                        Ok("edit") => {
                            if let Some(t) = self.ws.databases[&tasks].templates.first() {
                                self.db_ui.open_row = Some((tasks, t.id));
                            }
                        }
                        _ => {}
                    }
                    self.route = if std::env::var("PULSAR_ROUTE").as_deref() == Ok("menus:cal") {
                        Route::Calendar
                    } else {
                        Route::Database(tasks)
                    };
                }
                // Textos largos en la primera columna (PULSAR_WRAP=1 los ajusta en varias líneas).
                Ok("wrap") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let t = db.title_col();
                        for (k, r) in db.rows.iter_mut().enumerate() {
                            if k % 2 == 0 {
                                *r.text_mut(t) =
                                    "Una tarea con un título muy largo que no cabe en la columna"
                                        .into();
                            }
                        }
                        if std::env::var("PULSAR_WRAP").is_ok() {
                            let v = db.active_view;
                            db.views[v].wrap_cols.push(t);
                        }
                        self.route = Route::Database(d);
                    }
                }
                Ok("dashboard") if *frame == 1 => self.route = Route::Dashboard,
                Ok("db") if *frame == 1 => {
                    self.route = self
                        .ws
                        .db_order
                        .first()
                        .map(|d| Route::Database(*d))
                        .unwrap_or(Route::Dashboard)
                }
                Ok("board") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        self.ws.databases.get_mut(&d).unwrap().active_view = 1;
                        self.route = Route::Database(d);
                    }
                }
                Ok("viewmenu" | "viewchips") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let (c_name, c_state) = (db.columns[0].id, db.columns[1].id);
                        use pulsar_core::{Filter, FilterOp, Sort, View, ViewKind};
                        for k in [
                            ViewKind::Gallery,
                            ViewKind::List,
                            ViewKind::Timeline,
                            ViewKind::Chart,
                            ViewKind::Feed,
                        ] {
                            db.views.push(View::new(k));
                        }
                        let v = &mut db.views[0];
                        v.sorts.push(Sort {
                            col: c_name,
                            desc: false,
                        });
                        v.filters.push(Filter {
                            col: c_state,
                            op: FilterOp::Neq,
                            value: "Listo".into(),
                        });
                        v.search = "e".into();
                        self.route = Route::Database(d);
                    }
                }
                // Selecciona texto del primer párrafo para ver la barra flotante.
                Ok("selbar") if *frame == 5 => {
                    if let Route::Note(id) = self.route
                        && let Some(b) = self.ws.notes[&id]
                            .blocks
                            .iter()
                            .find(|b| b.kind.is_text() && b.text.chars().count() > 12)
                    {
                        let eid = editor::tid(b.id);
                        let mut st = egui::TextEdit::load_state(ctx, eid).unwrap_or_default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(9),
                        )));
                        st.store(ctx, eid);
                        ctx.memory_mut(|m| m.request_focus(eid));
                    }
                }
                // Galería con portadas en degradado en las tarjetas.
                Ok("gallerycover") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        use pulsar_core::{Cover, View, ViewKind};
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        db.views.push(View::new(ViewKind::Gallery));
                        db.active_view = db.views.len() - 1;
                        for (k, r) in db.rows.iter_mut().enumerate() {
                            r.cover = Some(Cover::Gradient((k as u8 * 3) % 10));
                        }
                        self.route = Route::Database(d);
                    }
                }
                // Colores de ejemplo en los primeros bloques de texto (menú Color del asa).
                Ok("blockmenu") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        let mut k = 0u8;
                        for b in n
                            .blocks
                            .iter_mut()
                            .filter(|b| b.kind.is_text() && !b.text.is_empty())
                        {
                            k += 1;
                            match k {
                                1 => b.color = 6,
                                2 => b.bg = 4,
                                3 => (b.color, b.bg) = (9, 2),
                                _ => {}
                            }
                        }
                    }
                }
                Ok("blockmenu") if *frame == 3 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get(&id)
                        && let Some(b) = n
                            .blocks
                            .iter()
                            .find(|b| b.kind.is_text() && !b.text.is_empty())
                    {
                        ctx.memory_mut(|m| m.open_popup(egui::Id::new(("bmenu", b.id))));
                    }
                }
                Ok("viewmenu") if *frame == 3 => {
                    if let Some(d) = self.ws.db_order.first() {
                        let vid = self.ws.databases[d].views[0].id;
                        ctx.memory_mut(|m| m.open_popup(egui::Id::new(("view-menu", vid))));
                    }
                }
                Ok("calendar") if *frame == 1 => self.route = Route::Calendar,
                Ok(v) if *frame == 1 && v.starts_with("calv:") => {
                    use cal_views::CalView;
                    self.route = Route::Calendar;
                    self.cal.view = match &v[5..] {
                        "day" => CalView::Day,
                        "4" => CalView::Days4,
                        "week" => CalView::Week,
                        "year" => CalView::Year,
                        "agenda" => CalView::Agenda,
                        _ => CalView::Month,
                    };
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        if let Some(col) = db
                            .columns
                            .iter()
                            .find(|c| c.kind == pulsar_core::ColumnKind::Date)
                            .map(|c| c.id)
                        {
                            let today = chrono::Local::now()
                                .date_naive()
                                .format("%Y-%m-%d")
                                .to_string();
                            for (k, t) in ["09:00", "14:30", "14:45"].iter().enumerate() {
                                if let Some(r) = db.rows.get_mut(k) {
                                    *r.text_mut(col) = format!("{today} {t}");
                                }
                            }
                        }
                    }
                }
                Ok(v) if *frame == 1 && v.starts_with("view:") => {
                    let kind = pulsar_core::ViewKind::ALL
                        .into_iter()
                        .find(|k| format!("view:{:?}", k).eq_ignore_ascii_case(v));
                    if let (Some(kind), Some(d)) = (kind, self.ws.db_order.first().copied()) {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        match db.views.iter().position(|x| x.kind == kind) {
                            Some(k) => db.active_view = k,
                            None => {
                                let mut nv = pulsar_core::View::new(kind);
                                nv.group_by =
                                    db.columns.iter().find(|c| c.kind.groupable()).map(|c| c.id);
                                db.views.push(nv);
                                db.active_view = db.views.len() - 1;
                            }
                        }
                        self.route = Route::Database(d);
                    }
                }
                Ok("search") if *frame == 1 => {
                    self.quick = Some(search::Quick::with_query(
                        &std::env::var("PULSAR_QUERY").unwrap_or_default(),
                    ))
                }
                Ok("slash") if *frame == 3 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                        && let Some(b) = n
                            .blocks
                            .iter_mut()
                            .find(|b| b.kind == pulsar_core::BlockKind::Todo)
                    {
                        b.kind = pulsar_core::BlockKind::Paragraph;
                        // PULSAR_SLASH="imagen": filtra el menú (para probar clics en él).
                        b.text = format!("/{}", std::env::var("PULSAR_SLASH").unwrap_or_default());
                        self.ed.pending_focus = Some((b.id, b.text.chars().count()));
                    }
                }
                Ok("gallery") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        if let Some(k) = db
                            .views
                            .iter()
                            .position(|v| v.kind == pulsar_core::ViewKind::Gallery)
                        {
                            db.active_view = k;
                        } else {
                            db.views
                                .push(pulsar_core::View::new(pulsar_core::ViewKind::Gallery));
                            db.active_view = db.views.len() - 1;
                        }
                        self.route = Route::Database(d);
                    }
                }
                Ok("float") if *frame == 1 => {
                    self.ws.settings.sidebar_hidden = true;
                    self.float_sidebar = true;
                }
                Ok("settings") if *frame == 1 => {
                    self.settings_tab = Some(settings::Tab::Appearance)
                }
                Ok("mcp") if *frame == 1 => {
                    self.ws.settings.mcp.enabled = true;
                    self.settings_tab = Some(settings::Tab::Mcp)
                }
                Ok("htmlpage") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        n.html = Some(
                            pulsar_core::html::blank_template().replace(
                                "<p>Escribe aquí tu HTML, CSS y JavaScript.</p>",
                                "<p id=\"o\">JS no corrió</p><script>document.getElementById('o').textContent='Vista integrada: JS y CSS funcionan';fetch('http://127.0.0.1:8765/fetch').catch(()=>{});</script>",
                            ),
                        );
                        if std::env::var("PULSAR_HTMLVIEW").is_ok() {
                            ctx.data_mut(|d| {
                                d.insert_temp(egui::Id::new(("html-view-mode", id)), true)
                            });
                        }
                        n.title = "Página HTML".into();
                    }
                }
                Ok("data") if *frame == 1 => self.settings_tab = Some(settings::Tab::Data),
                Ok("accounts") if *frame == 1 => self.settings_tab = Some(settings::Tab::Accounts),
                Ok("shortcuts") if *frame == 1 => {
                    self.settings_tab = Some(settings::Tab::Shortcuts)
                }
                Ok("experimental") if *frame == 1 => {
                    self.settings_tab = Some(settings::Tab::Experimental)
                }
                Ok("player") if *frame == 1 => {
                    self.ws.settings.ytm_bridge = true;
                    self.player_open = true;
                }
                Ok("datatab") if *frame == 1 => self.settings_tab = Some(settings::Tab::Data),
                Ok("fx" | "fxnotif") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        self.route = Route::Database(d);
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let mut a =
                            pulsar_core::Column::new("Plazo", pulsar_core::ColumnKind::Formula);
                        a.formula =
                            r#"if(prop("Fecha") < today(), style("Vencida", "red"), "En plazo")"#
                                .into();
                        let mut b =
                            pulsar_core::Column::new("Aviso", pulsar_core::ColumnKind::Formula);
                        b.formula = r#"notify(prop("Fecha") < today() + 0, "Vencida: " + prop("Nombre"), prop("Fecha"))"#.into();
                        db.columns.extend([a, b]);
                    }
                }
                Ok("fx") if *frame == 4 => {
                    if let Some(d) = self.ws.db_order.first().copied()
                        && let Some(c) = self.ws.databases[&d]
                            .columns
                            .iter()
                            .find(|c| c.name == "Plazo")
                    {
                        formula_ui::request_open(ctx, c.id);
                    }
                }
                Ok("fxnotif") if *frame == 6 => {
                    ctx.memory_mut(|m| m.open_popup(egui::Id::new("notifications")))
                }
                Ok("notifx") if *frame == 3 => {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("notify-how"), true));
                    ctx.memory_mut(|m| m.open_popup(egui::Id::new("notifications")))
                }
                Ok("vs") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        self.route = Route::Database(d);
                        self.ws.databases.get_mut(&d).unwrap().active_view = 0;
                        if std::env::var("PULSAR_VS_PAGE").as_deref() == Ok("apply") {
                            let db = self.ws.databases.get_mut(&d).unwrap();
                            let status = db.columns[1].id;
                            let v = &mut db.views[0];
                            v.v_lines = true;
                            v.limit = 3;
                            v.colors.push(pulsar_core::ColorRule {
                                filter: pulsar_core::Filter {
                                    col: status,
                                    op: pulsar_core::FilterOp::Eq,
                                    value: "Listo".into(),
                                },
                                color: 4,
                            });
                        }
                    }
                }
                Ok("vs") if *frame == 4 => {
                    if let Some(d) = self.ws.db_order.first().copied()
                        && let Some(v) = self.ws.databases[&d].views.first()
                    {
                        let page = std::env::var("PULSAR_VS_PAGE").unwrap_or_default();
                        view_settings::shot_open(ctx, v.id, &page);
                    }
                }
                Ok("notif") if *frame == 3 => {
                    ctx.memory_mut(|m| m.open_popup(egui::Id::new("notifications")))
                }
                Ok("blocks") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        let mut yt = Block::new(K::Embed);
                        yt.src = "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into();
                        let mut web = Block::new(K::Embed);
                        web.src = "https://www.rust-lang.org/".into();
                        let mut img = Block::new(K::Image);
                        img.src = "test.png".into();
                        img.width = 0.5;
                        n.cover = None;
                        n.blocks = vec![
                            Block::text(K::H2, "Insertados"),
                            web,
                            {
                                let mut sp = Block::new(K::Embed);
                                sp.src = "https://open.spotify.com/playlist/0vvXsWCC9xrXsKd4FyS8kM"
                                    .into();
                                sp
                            },
                            yt,
                            img,
                        ];
                    }
                }
                Ok("colbug") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                        && let Some(d) = self.ws.db_order.first().copied()
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let g = pulsar_core::new_id();
                        let mut db = Block::new(K::Database);
                        db.target = Some(d);
                        let mut img = Block::new(K::Image);
                        img.src = "small150.png".into();
                        img.width = 0.6;
                        let mut card = Block::new(K::Embed);
                        card.src = "https://indify.co/".into();
                        for (b, col, w) in [
                            (&mut db, 0u8, 0.15f32),
                            (&mut img, 1, 0.85),
                            (&mut card, 1, 0.85),
                        ] {
                            b.group = g;
                            b.col = col;
                            b.colw = w;
                        }
                        n.blocks = vec![Block::text(K::H2, "Columnas"), db, img, card];
                    }
                }
                Ok("col3") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                        && let Some(d) = self.ws.db_order.first().copied()
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let g = pulsar_core::new_id();
                        let mut left =
                            Block::text(K::Paragraph, "Columna izquierda con texto de ejemplo");
                        let mut db = Block::new(K::Database);
                        db.target = Some(d);
                        let mut right =
                            Block::text(K::Paragraph, "Columna derecha con texto de ejemplo");
                        for (b, col, w) in [
                            (&mut left, 0u8, 1.0f32),
                            (&mut db, 1, 2.0),
                            (&mut right, 2, 1.0),
                        ] {
                            b.group = g;
                            b.col = col;
                            b.colw = w;
                        }
                        n.blocks = vec![Block::text(K::H2, "Tres columnas"), left, db, right];
                        if std::env::var("PULSAR_HIDETITLE").is_ok()
                            && let Some(d) = self.ws.databases.get_mut(&d)
                            && let Some(v) = d.views.get_mut(d.active_view)
                        {
                            v.hide_title = true;
                        }
                    }
                }
                Ok("imgs") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let mut a = Block::new(K::Image);
                        a.src = "small150.png".into();
                        a.width = 0.4;
                        let mut b = Block::new(K::Image);
                        b.src = "small150.png".into();
                        b.width = 0.45;
                        b.crop = [0.15, 0.2, 0.15, 0.1];
                        if std::env::var("PULSAR_CROP").is_ok() {
                            ctx.data_mut(|d| {
                                d.insert_temp(
                                    egui::Id::new(("img-crop", a.id)),
                                    [0.1f32, 0.15, 0.2, 0.1],
                                )
                            });
                        }
                        n.blocks = vec![Block::text(K::H2, "Imágenes"), a, b];
                    }
                }
                Ok("imgempty") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let img = Block::new(K::Image);
                        if std::env::var("PULSAR_OPEN_PICKER").is_ok() {
                            crate::embed::want_image_picker(img.id);
                        }
                        n.blocks = vec![Block::text(K::H2, "Imagen"), img];
                        if std::env::var("PULSAR_WITH_PLAYER").is_ok() {
                            let mut sp = Block::new(K::Embed);
                            sp.src =
                                "https://open.spotify.com/playlist/0vvXsWCC9xrXsKd4FyS8kM".into();
                            n.blocks.push(sp);
                        }
                    }
                }
                Ok("links" | "paste") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        let mut file = Block::new(K::Embed);
                        file.src = "files/x/Informe trimestral.pdf".into();
                        let empty = Block::new(K::Embed);
                        let para = Block::text(K::Paragraph, "Lista: ");
                        if std::env::var("PULSAR_ROUTE").as_deref() == Ok("paste") {
                            self.ed.pending_focus = Some((para.id, 7));
                        } else {
                            crate::embed::want_focus(empty.id);
                        }
                        n.cover = None;
                        n.blocks = vec![
                            Block::text(K::H2, "Enlaces"),
                            Block::text(
                                K::Paragraph,
                                "Docs en https://www.rust-lang.org/learn y la [guía de egui](https://docs.rs/egui) para leer.",
                            ),
                            para,
                            file,
                            empty,
                        ];
                    }
                }
                Ok("gallery") if *frame == 2 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        db.rows[0].cover = Some(Cover::Image("test.png".into()));
                        db.rows[2].cover = Some(Cover::Gradient(4));
                        // PULSAR_GALSIZE=0|1|2 y PULSAR_GALPREV=1: tamaño y vista previa de las tarjetas.
                        if let Some(v) = db
                            .views
                            .iter_mut()
                            .find(|v| v.kind == pulsar_core::ViewKind::Gallery)
                        {
                            if let Ok(k) = std::env::var("PULSAR_GALSIZE") {
                                v.card_size = k.parse().unwrap_or(1);
                            }
                            if std::env::var("PULSAR_GALPREV").is_ok() {
                                v.card_preview = 1;
                            }
                        }
                    }
                }
                Ok("peek") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let row = &mut db.rows[1];
                        row.icon = "📝".into();
                        row.blocks = vec![
                            Block::text(
                                pulsar_core::BlockKind::Callout,
                                "Entregar el borrador antes del viernes · revisar con el equipo.",
                            ),
                            Block::text(pulsar_core::BlockKind::H2, "Temario"),
                            Block::text(pulsar_core::BlockKind::Bullet, "Introducción y objetivos"),
                            Block::text(
                                pulsar_core::BlockKind::Bullet,
                                "Instalación y primeros pasos",
                            ),
                            Block::text(pulsar_core::BlockKind::Todo, "Capturas de pantalla"),
                        ];
                        row.cover = Some(Cover::Gradient(2));
                        self.db_ui.open_row = Some((d, row.id));
                        self.route = Route::Database(d);
                    }
                }
                Ok("graph") if *frame == 1 => {
                    self.ws.settings.exp_graph = true;
                    // Unas cuantas páginas enlazadas para que el grafo tenga forma.
                    use pulsar_core::BlockKind as K;
                    let root = self.ws.create_note(None);
                    self.ws.notes.get_mut(&root).unwrap().title = "Proyecto Pulsar".into();
                    let mut kids = vec![];
                    for t in [
                        "Diseño",
                        "Ideas",
                        "Reuniones",
                        "Hoja de ruta",
                        "Investigación",
                    ] {
                        let k = self.ws.create_note(Some(root));
                        self.ws.notes.get_mut(&k).unwrap().title = t.into();
                        kids.push(k);
                    }
                    for (i, t) in [
                        "Paleta de colores",
                        "Tipografía",
                        "Iconos",
                        "Lluvia de ideas",
                        "Acta 1",
                        "Acta 2",
                        "Q1",
                        "Q2",
                        "Fuentes",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let k = self.ws.create_note(Some(kids[i * kids.len() / 9]));
                        self.ws.notes.get_mut(&k).unwrap().title = (*t).into();
                    }
                    let welcome = self.ws.root_order[0];
                    for (from, to) in [
                        (kids[1], kids[0]),
                        (kids[3], kids[2]),
                        (kids[4], welcome),
                        (kids[1], welcome),
                    ] {
                        let mut b = Block::new(K::Page);
                        b.target = Some(to);
                        self.ws.notes.get_mut(&from).unwrap().blocks.push(b);
                    }
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let mut b = Block::new(K::Database);
                        b.target = Some(d);
                        self.ws.notes.get_mut(&kids[3]).unwrap().blocks.push(b);
                    }
                    self.route = Route::Graph;
                }
                Ok("boards" | "boardfull" | "frame") if *frame == 1 => {
                    self.ws.settings.exp_boards = true;
                    if let Route::Note(id) = self.route {
                        use pulsar_core::BlockKind as K;
                        let mut mm = Block::new(K::Board);
                        mm.board = Some(Box::new(board::template(1)));
                        let mut demo = Block::new(K::Board);
                        demo.board = Some(Box::new(match std::env::var("PULSAR_TPL") {
                            Ok(k) => {
                                let mut b = pulsar_core::board::Board::diagram_template(
                                    k.parse().unwrap_or(0),
                                );
                                b.add_mind_map([0.0, 0.0], pulsar_core::board::MindMap::Right);
                                b
                            }
                            Err(_) => board::shot_demo(Some(id)),
                        }));
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        n.blocks = if std::env::var("PULSAR_ROUTE").as_deref() == Ok("frame") {
                            vec![Block::text(K::H2, "Frame"), demo, Block::new(K::Paragraph)]
                        } else {
                            vec![
                                Block::text(K::H2, "Mapa mental"),
                                mm,
                                Block::text(K::H2, "Frame"),
                                demo,
                                Block::new(K::Paragraph),
                            ]
                        };
                    }
                }
                Ok("boardfull") if *frame == 3 => {
                    if let Route::Note(id) = self.route
                        && let Some(b) = self.ws.notes[&id]
                            .blocks
                            .iter()
                            .filter(|b| b.kind == pulsar_core::BlockKind::Board)
                            .nth(1)
                    {
                        board::shot_open(b.id, &std::env::var("PULSAR_TOOL").unwrap_or_default());
                    }
                }
                // Bloque botón con pasos: PULSAR_BTN=edit abre su editor, =run lo ejecuta.
                Ok("button") if *frame == 1 => {
                    if let Route::Note(id) = self.route {
                        use pulsar_core::{Assign, BlockKind as K, ButtonCfg, PageRef, Step};
                        let tasks = self.ws.db_order.first().copied();
                        let mut b = Block::new(K::Button);
                        b.button = Some(Box::new(ButtonCfg {
                            label: "Reportar un error".into(),
                            icon: "🐞".into(),
                            steps: vec![
                                Step::AddPage {
                                    db: tasks,
                                    props: Vec::<Assign>::new(),
                                },
                                Step::OpenPage {
                                    page: PageRef::Created,
                                    full: false,
                                },
                                Step::Confirm {
                                    text: "¿Seguro?".into(),
                                },
                            ],
                        }));
                        let bid = b.id;
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        n.blocks = vec![Block::text(K::H2, "Botones"), b, Block::new(K::Paragraph)];
                        match std::env::var("PULSAR_BTN").as_deref() {
                            Ok("edit") => {
                                self.btn_edit = Some(BtnTarget::NoteBlock {
                                    note: id,
                                    block: bid,
                                })
                            }
                            Ok("run") => {
                                self.btn_confirm = Some(BtnConfirm {
                                    target: BtnTarget::NoteBlock {
                                        note: id,
                                        block: bid,
                                    },
                                    row: None,
                                    text: "¿Seguro?".into(),
                                    next: 2,
                                })
                            }
                            _ => {}
                        }
                    }
                }
                // Demo: imagen a la izquierda en 2 columnas y, debajo, un botón que crea una tarea.
                Ok("buttondemo") if *frame == 1 => {
                    if let Route::Note(id) = self.route {
                        use pulsar_core::{Assign, BlockKind as K, ButtonCfg, PageRef, Step};
                        self.db_ui.row_props_open = std::env::var("PULSAR_PROPS").is_ok();
                        let assets = self.db_ui.asset_dir.clone();
                        let _ = std::fs::create_dir_all(&assets);
                        let _ = std::fs::copy(
                            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"),
                            assets.join("demo.png"),
                        );
                        let tasks = self.ws.db_order.first().copied();
                        let title = tasks
                            .and_then(|d| self.ws.databases.get(&d))
                            .map(|d| d.title_col());
                        let g = pulsar_core::new_id();
                        let mut img = Block::new(K::Image);
                        img.src = "demo.png".into();
                        let mut btn = Block::new(K::Button);
                        btn.button = Some(Box::new(ButtonCfg {
                            label: "Crear tarea".into(),
                            icon: "✅".into(),
                            steps: vec![
                                Step::AddPage {
                                    db: tasks,
                                    props: title
                                        .map(|c| Assign {
                                            col: c,
                                            value: "Revisar la imagen @today".into(),
                                        })
                                        .into_iter()
                                        .collect(),
                                },
                                Step::InsertBlocks {
                                    blocks: vec![Block::text(
                                        K::Paragraph,
                                        "Bloque insertado por el botón",
                                    )],
                                    above: std::env::var("PULSAR_ABOVE").is_ok(),
                                },
                                Step::OpenPage {
                                    page: PageRef::Created,
                                    full: false,
                                },
                            ],
                        }));
                        let mut left = [img, btn];
                        for b in &mut left {
                            b.group = g;
                            b.col = 0;
                        }
                        let mut right = Block::text(K::Paragraph, "Texto a la derecha");
                        right.group = g;
                        right.col = 1;
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        let [a, b] = left;
                        n.blocks = vec![
                            Block::text(K::H2, "Demo"),
                            a,
                            b,
                            right,
                            Block::new(K::Paragraph),
                        ];
                    }
                }
                Ok("equation") if *frame == 1 => {
                    if let Route::Note(id) = self.route {
                        use pulsar_core::BlockKind as K;
                        let eq = |t: &str| Block::text(K::Equation, t);
                        let editing = eq(r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}");
                        math::want_edit(editing.id);
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        n.blocks = vec![
                            Block::text(K::H2, "Ecuaciones"),
                            editing,
                            Block::text(K::Paragraph, "Fórmula general de segundo grado:"),
                            eq(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"),
                            eq(
                                r"\sum_{k=1}^{n} k^2 = \frac{n(n+1)(2n+1)}{6} \qquad \lim_{x \to 0} \frac{\sin x}{x} = 1",
                            ),
                            eq(
                                r"A = \begin{pmatrix} a_{11} & a_{12} \\ a_{21} & a_{22} \end{pmatrix}, \quad |x| = \begin{cases} x & x \geq 0 \\ -x & \text{si no} \end{cases}",
                            ),
                            eq(
                                r"\left( \vec{F} \cdot \hat{n} \right) \in \mathbb{R}, \quad \binom{n}{k} = \frac{n!}{k!\,(n-k)!}, \quad \sqrt[3]{\alpha + \beta}",
                            ),
                            Block::new(K::Paragraph),
                        ];
                    }
                }
                Ok("dblist") if *frame == 2 => self.route = Route::Databases,
                Ok("cover") if *frame == 3 => {
                    if let Route::Note(id) = self.route {
                        ctx.memory_mut(|m| m.open_popup(egui::Id::new(("cover-menu", id))));
                    }
                }
                _ => {}
            }
            if std::env::var("PULSAR_ROUTE").as_deref() == Ok("iconpick") {
                egui::Window::new("iconos")
                    .fixed_pos([300.0, 70.0])
                    .show(ctx, |ui| {
                        if *frame == 2 {
                            let sid = ui.id().with("iconset-picker");
                            let _ = sid;
                        }
                        iconset::picker(ui, std::env::var("PULSAR_RICH").is_ok());
                    });
            }
            if std::env::var("PULSAR_ROUTE").as_deref() == Ok("picker") {
                egui::Window::new(tr("main.property_type"))
                    .fixed_pos([300.0, 70.0])
                    .show(ctx, |ui| {
                        db_props::type_picker(ui, None, &mut self.db_ui.type_search);
                    });
                egui::Window::new(tr("main.add_a_view"))
                    .fixed_pos([740.0, 70.0])
                    .show(ctx, |ui| {
                        database::view_grid(ui, None);
                    });
            }
            if *frame
                == std::env::var("PULSAR_SHOT_FRAME")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(40)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let path = path.clone();
            let shot = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ =
                    image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8);
                // PULSAR_HOLD=<segundos>: deja la ventana abierta (para capturarla desde fuera).
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                let hold: f32 = std::env::var("PULSAR_HOLD")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0);
                if START
                    .get_or_init(std::time::Instant::now)
                    .elapsed()
                    .as_secs_f32()
                    >= hold
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            ctx.request_repaint();
        }
    }
}
