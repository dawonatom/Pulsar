//! Visor de PDF nativo (sin navegador): las páginas se dibujan con `hayro` (Rust puro, CPU) en
//! un hilo aparte y se muestran como texturas. Tiene miniaturas, zoom y resaltado; los
//! resaltados se guardan junto al archivo (`<archivo>.hl.json`) sin tocar el PDF.
use crate::i18n::tr;
use crate::icons;
use crate::theme::pal;
use eframe::egui::{
    self, Align, Color32, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

const COLORS: [Color32; 4] = [
    Color32::from_rgb(255, 214, 10),
    Color32::from_rgb(80, 220, 120),
    Color32::from_rgb(255, 105, 180),
    Color32::from_rgb(90, 170, 255),
];

struct Req {
    page: usize,
    /// Escala en milésimas (1000 = 1 píxel por punto del PDF).
    scale: u32,
}

enum Resp {
    Meta(Vec<(f32, f32)>),
    Failed,
    Page {
        page: usize,
        scale: u32,
        size: [usize; 2],
        rgba: Vec<u8>,
    },
}

/// Resaltado: página y rectángulo en fracciones de la página (0..1).
#[derive(Clone, Copy)]
struct Hl {
    page: usize,
    r: [f32; 4],
    color: usize,
}

struct Doc {
    path: PathBuf,
    tx: Sender<Req>,
    rx: Receiver<Resp>,
    sizes: Option<Vec<(f32, f32)>>,
    failed: bool,
    pages: HashMap<usize, (u32, egui::TextureHandle)>,
    thumbs: HashMap<usize, (u32, egui::TextureHandle)>,
    pending: HashSet<(usize, u32)>,
    hl: Vec<Hl>,
    undo: Vec<Vec<Hl>>,
    redo: Vec<Vec<Hl>>,
    zoom: f32,
    fitted: bool,
    cur: usize,
    jump: Option<usize>,
    mark: Option<usize>,
    drag: Option<(usize, Pos2)>,
    used: f64,
}

thread_local! {
    static DOCS: RefCell<HashMap<String, Doc>> = RefCell::new(HashMap::new());
}

fn worker(path: PathBuf, rx: Receiver<Req>, tx: Sender<Resp>, ctx: egui::Context) {
    let Ok(bytes) = std::fs::read(&path) else {
        let _ = tx.send(Resp::Failed);
        return;
    };
    let Ok(pdf) = Pdf::new(bytes) else {
        let _ = tx.send(Resp::Failed);
        return;
    };
    let pages = pdf.pages();
    let sizes: Vec<(f32, f32)> = pages.iter().map(|p| p.render_dimensions()).collect();
    let _ = tx.send(Resp::Meta(sizes));
    ctx.request_repaint();
    let cache = RenderCache::new();
    let settings = InterpreterSettings::default();
    let rs = RenderSettings::default();
    let mut queue: Vec<Req> = Vec::new();
    loop {
        if queue.is_empty() {
            match rx.recv() {
                Ok(r) => queue.push(r),
                Err(_) => return,
            }
        }
        while let Ok(r) = rx.try_recv() {
            queue.push(r);
        }
        // Lo último que se pidió es lo que se está viendo.
        let Some(req) = queue.pop() else { continue };
        let Some(page) = pages.get(req.page) else {
            continue;
        };
        let s = req.scale as f32 / 1000.0;
        let pm = render(
            page,
            &cache,
            &settings,
            &rs,
            &PixmapSettings {
                x_scale: s,
                y_scale: s,
                bg_color: hayro::vello_cpu::color::palette::css::WHITE,
            },
        );
        let size = [pm.width() as usize, pm.height() as usize];
        let rgba = pm.data_as_u8_slice().to_vec();
        if tx
            .send(Resp::Page {
                page: req.page,
                scale: req.scale,
                size,
                rgba,
            })
            .is_err()
        {
            return;
        }
        ctx.request_repaint();
    }
}

fn hl_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".hl.json");
    PathBuf::from(s)
}

fn load_hl(p: &Path) -> Vec<Hl> {
    let Ok(t) = std::fs::read_to_string(hl_path(p)) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(a)) = serde_json::from_str::<serde_json::Value>(&t) else {
        return Vec::new();
    };
    a.iter()
        .filter_map(|v| {
            let v = v.as_array()?;
            let f = |i: usize| v.get(i).and_then(|x| x.as_f64()).map(|x| x as f32);
            Some(Hl {
                page: f(0)? as usize,
                r: [f(1)?, f(2)?, f(3)?, f(4)?],
                color: (f(5)? as usize).min(COLORS.len() - 1),
            })
        })
        .collect()
}

fn save_hl(p: &Path, hl: &[Hl]) {
    let v: Vec<serde_json::Value> = hl
        .iter()
        .map(|h| serde_json::json!([h.page, h.r[0], h.r[1], h.r[2], h.r[3], h.color]))
        .collect();
    if hl.is_empty() {
        let _ = std::fs::remove_file(hl_path(p));
    } else if let Err(e) = std::fs::write(hl_path(p), serde_json::Value::Array(v).to_string()) {
        log::error!("No se pudieron guardar los resaltados: {e}");
    }
}

impl Doc {
    fn open(ctx: &egui::Context, path: &Path) -> Self {
        let (qtx, qrx) = channel();
        let (rtx, rrx) = channel();
        let (p, c) = (path.to_path_buf(), ctx.clone());
        std::thread::spawn(move || worker(p, qrx, rtx, c));
        Doc {
            path: path.to_path_buf(),
            tx: qtx,
            rx: rrx,
            sizes: None,
            failed: false,
            pages: HashMap::new(),
            thumbs: HashMap::new(),
            pending: HashSet::new(),
            hl: load_hl(path),
            undo: Vec::new(),
            redo: Vec::new(),
            zoom: 1.0,
            fitted: false,
            cur: 0,
            jump: None,
            mark: None,
            drag: None,
            used: 0.0,
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(r) = self.rx.try_recv() {
            match r {
                Resp::Meta(s) => self.sizes = Some(s),
                Resp::Failed => self.failed = true,
                Resp::Page {
                    page,
                    scale,
                    size,
                    rgba,
                } => {
                    self.pending.remove(&(page, scale));
                    let img = egui::ColorImage::from_rgba_premultiplied(size, &rgba);
                    let tex = ctx.load_texture(
                        format!("pdf{page}-{scale}"),
                        img,
                        egui::TextureOptions::LINEAR,
                    );
                    if scale < 400 {
                        self.thumbs.insert(page, (scale, tex));
                    } else {
                        self.pages.insert(page, (scale, tex));
                    }
                }
            }
        }
    }

    fn want(&mut self, page: usize, scale: u32) {
        if self.pending.insert((page, scale)) {
            let _ = self.tx.send(Req { page, scale });
        }
    }
}

fn quant(s: f32) -> u32 {
    ((s * 4.0).ceil().max(1.0) * 250.0) as u32
}

/// Visor completo (miniaturas + páginas). `title` y `back` dibujan la barra superior.
pub fn viewer(ui: &mut Ui, path: &Path) {
    show(ui, path, "viewer", true, ui.available_height());
}

/// PDF incrustado en una página (altura fija, sin miniaturas).
pub fn embedded(ui: &mut Ui, path: &Path, key: &str, width: f32, height: f32) -> Rect {
    let mut rect = Rect::NOTHING;
    ui.vertical(|ui| {
        ui.set_width(width);
        rect = show(ui, path, key, false, height);
    });
    rect
}

/// Libera los documentos que llevan tiempo sin dibujarse.
pub fn gc(ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    DOCS.with(|d| d.borrow_mut().retain(|_, doc| now - doc.used < 20.0));
}

fn show(ui: &mut Ui, path: &Path, key: &str, thumbs: bool, height: f32) -> Rect {
    let ctx = ui.ctx().clone();
    let id = format!("{key}|{}", path.display());
    DOCS.with(|d| {
        let mut d = d.borrow_mut();
        let doc = d.entry(id).or_insert_with(|| Doc::open(&ctx, path));
        doc.used = ctx.input(|i| i.time);
        doc.poll(&ctx);
        draw(ui, doc, thumbs, height)
    })
}

fn draw(ui: &mut Ui, doc: &mut Doc, thumbs: bool, height: f32) -> Rect {
    let p = pal();
    let width = ui.available_width();
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(*ui.layout()));
    let ui = &mut ui;
    if !thumbs {
        ui.painter().rect_filled(area, 10.0, p.code_bg);
        ui.painter().rect_stroke(
            area,
            10.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    }
    let sizes = match (&doc.sizes, doc.failed) {
        (Some(s), _) if !s.is_empty() => s.clone(),
        (_, true) | (Some(_), _) => {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(tr("pdf.error")).color(p.muted));
            });
            return area;
        }
        _ => {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(tr("files.loading")).color(p.faint));
            });
            return area;
        }
    };
    let n = sizes.len();
    let max_w = sizes.iter().map(|s| s.0).fold(1.0, f32::max);
    if !thumbs {
        doc.fitted = false;
    }
    if !doc.fitted {
        doc.fitted = true;
        let side = if thumbs { 160.0 } else { 40.0 };
        doc.zoom = ((width - side) / max_w).clamp(0.3, 3.0);
    }

    // Barra de herramientas, centrada en vertical.
    let bar_h = 36.0;
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, bar_h), Sense::hover());
    ui.painter().line_segment(
        [bar.left_bottom(), bar.right_bottom()],
        Stroke::new(1.0, p.border),
    );
    let (mut do_undo, mut do_redo) = (false, false);
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(Vec2::new(10.0, 0.0)))
            .layout(egui::Layout::left_to_right(Align::Center)),
    );
    {
        let ui = &mut bar_ui;
        ui.spacing_mut().item_spacing.x = 8.0;
        if thumbs {
            if icons::button(ui, icons::minus(), 15.0, p.muted).clicked() {
                doc.zoom = (doc.zoom / 1.2).max(0.2);
            }
            ui.label(
                RichText::new(format!("{:.0}%", doc.zoom * 100.0))
                    .size(12.5)
                    .color(p.muted),
            );
            if icons::button(ui, icons::plus(), 15.0, p.muted).clicked() {
                doc.zoom = (doc.zoom * 1.2).min(5.0);
            }
            if icons::button(ui, icons::maximize(), 15.0, p.muted)
                .on_hover_text(tr("pdf.fit"))
                .clicked()
            {
                doc.fitted = false;
            }
            ui.separator();
        }
        if icons::button(ui, icons::chevron_left(), 15.0, p.muted).clicked() && doc.cur > 0 {
            doc.jump = Some(doc.cur - 1);
        }
        ui.label(
            RichText::new(format!("{} / {n}", doc.cur + 1))
                .size(12.5)
                .color(p.muted),
        );
        if icons::button(ui, icons::chevron_right(), 15.0, p.muted).clicked() && doc.cur + 1 < n {
            doc.jump = Some(doc.cur + 1);
        }
        if thumbs {
            ui.separator();
            if icons::button(
                ui,
                icons::undo(),
                15.0,
                if doc.undo.is_empty() {
                    p.faint
                } else {
                    p.muted
                },
            )
            .on_hover_text("Ctrl+Z")
            .clicked()
            {
                do_undo = true;
            }
            if icons::button(
                ui,
                icons::redo(),
                15.0,
                if doc.redo.is_empty() {
                    p.faint
                } else {
                    p.muted
                },
            )
            .on_hover_text("Ctrl+Y")
            .clicked()
            {
                do_redo = true;
            }
            ui.label(RichText::new(tr("pdf.highlight")).size(12.5).color(p.muted));
            for (i, c) in COLORS.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                let on = doc.mark == Some(i);
                ui.painter().circle_filled(r.center(), 6.5, *c);
                if on || resp.hovered() {
                    ui.painter().circle_stroke(
                        r.center(),
                        9.0,
                        Stroke::new(1.5, if on { p.text } else { p.faint }),
                    );
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    doc.mark = if on { None } else { Some(i) };
                }
            }
        }
    }

    if thumbs || ui.rect_contains_pointer(area) {
        let (z, y) = ui.input_mut(|i| {
            let redo_shift = i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::Z,
            );
            let y = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y) || redo_shift;
            (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), y)
        });
        do_undo |= z;
        do_redo |= y;
    }
    if do_undo && let Some(prev) = doc.undo.pop() {
        doc.redo.push(std::mem::replace(&mut doc.hl, prev));
        save_hl(&doc.path, &doc.hl);
    }
    if do_redo && let Some(next) = doc.redo.pop() {
        doc.undo.push(std::mem::replace(&mut doc.hl, next));
        save_hl(&doc.path, &doc.hl);
    }

    let body = Rect::from_min_max(Pos2::new(area.min.x, bar.max.y + 1.0), area.max);
    let (thumb_area, page_area) = if thumbs {
        let split = body.min.x + 132.0;
        (
            Some(Rect::from_min_max(body.min, Pos2::new(split, body.max.y))),
            Rect::from_min_max(Pos2::new(split, body.min.y), body.max),
        )
    } else {
        (None, body)
    };

    // Miniaturas.
    if let Some(ta) = thumb_area {
        let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(ta));
        tui.painter().rect_filled(ta, 0.0, p.sidebar);
        egui::ScrollArea::vertical()
            .id_salt("pdf-thumbs")
            .auto_shrink([false, false])
            .show(&mut tui, |ui| {
                ui.add_space(8.0);
                for (i, (w, h)) in sizes.iter().enumerate() {
                    let tw = 96.0;
                    let th = tw * h / w;
                    let (r, resp) = ui.allocate_exact_size(
                        Vec2::new(ta.width() - 4.0, th + 22.0),
                        Sense::click(),
                    );
                    let img = Rect::from_center_size(
                        Pos2::new(r.center().x, r.min.y + th / 2.0 + 2.0),
                        Vec2::new(tw, th),
                    );
                    if ui.is_rect_visible(r) {
                        let scale = quant(tw / w).min(375);
                        if doc.thumbs.get(&i).is_none_or(|t| t.0 != scale) {
                            doc.want(i, scale);
                        }
                        ui.painter().rect_filled(img, 2.0, Color32::WHITE);
                        if let Some((_, t)) = doc.thumbs.get(&i) {
                            ui.painter().image(
                                t.id(),
                                img,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        let cur = i == doc.cur;
                        ui.painter().rect_stroke(
                            img,
                            2.0,
                            Stroke::new(
                                if cur { 2.0 } else { 1.0 },
                                if cur { p.primary } else { p.border },
                            ),
                            egui::StrokeKind::Outside,
                        );
                        ui.painter().text(
                            Pos2::new(r.center().x, img.max.y + 10.0),
                            egui::Align2::CENTER_CENTER,
                            format!("{}", i + 1),
                            egui::FontId::proportional(11.5),
                            if cur { p.text } else { p.faint },
                        );
                    }
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        doc.jump = Some(i);
                    }
                }
            });
    }

    // Páginas.
    let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(page_area));
    if pui.rect_contains_pointer(page_area) {
        let z = pui.input(|i| i.zoom_delta());
        if z != 1.0 {
            doc.zoom = (doc.zoom * z).clamp(0.2, 5.0);
        }
    }
    let ppp = ui.ctx().pixels_per_point();
    let gap = 14.0;
    let zoom = doc.zoom;
    let mut changed = false;
    egui::ScrollArea::both()
        .id_salt("pdf-pages")
        .auto_shrink([false, false])
        .show(&mut pui, |ui| {
            let content_w = (max_w * zoom + 40.0).max(ui.available_width());
            ui.add_space(gap);
            let view = ui.clip_rect();
            for (i, (w, h)) in sizes.iter().enumerate() {
                let (pw, ph) = (w * zoom, h * zoom);
                let (row, _) =
                    ui.allocate_exact_size(Vec2::new(content_w, ph + gap), Sense::hover());
                let r = Rect::from_min_size(
                    Pos2::new(row.min.x + (content_w - pw) / 2.0, row.min.y),
                    Vec2::new(pw, ph),
                );
                if doc.jump == Some(i) {
                    ui.scroll_to_rect(row, Some(Align::TOP));
                    doc.jump = None;
                    doc.cur = i;
                }
                if !ui.is_rect_visible(r) {
                    continue;
                }
                if r.intersects(Rect::from_center_size(
                    view.center(),
                    Vec2::new(view.width(), 2.0),
                )) {
                    doc.cur = i;
                }
                let scale = quant(zoom * ppp).min(4000);
                if doc.pages.get(&i).is_none_or(|t| t.0 != scale) {
                    doc.want(i, scale);
                }
                ui.painter().rect_filled(
                    r.translate(Vec2::new(0.0, 1.5)),
                    2.0,
                    Color32::from_black_alpha(40),
                );
                ui.painter().rect_filled(r, 0.0, Color32::WHITE);
                ui.painter().rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Outside,
                );
                if let Some((_, t)) = doc.pages.get(&i) {
                    ui.painter().image(
                        t.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let to_screen = |f: [f32; 4]| {
                    Rect::from_min_max(
                        Pos2::new(r.min.x + f[0] * pw, r.min.y + f[1] * ph),
                        Pos2::new(r.min.x + f[2] * pw, r.min.y + f[3] * ph),
                    )
                };
                for h in doc.hl.iter().filter(|h| h.page == i) {
                    let c = COLORS[h.color];
                    ui.painter().rect_filled(
                        to_screen(h.r),
                        1.0,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 95),
                    );
                }
                let marking = doc.mark.is_some();
                let resp = ui.interact(
                    r,
                    egui::Id::new(("pdf-page", i)),
                    if marking {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    },
                );
                let frac = |pos: Pos2| {
                    Pos2::new(
                        ((pos.x - r.min.x) / pw).clamp(0.0, 1.0),
                        ((pos.y - r.min.y) / ph).clamp(0.0, 1.0),
                    )
                };
                if marking {
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                    }
                    if resp.drag_started()
                        && let Some(pos) = resp.interact_pointer_pos()
                    {
                        doc.drag = Some((i, frac(pos)));
                    }
                    if let (Some((pg, a)), Some(pos)) = (doc.drag, resp.interact_pointer_pos())
                        && pg == i
                    {
                        let b = frac(pos);
                        let c = COLORS[doc.mark.unwrap_or(0)];
                        ui.painter().rect_filled(
                            to_screen([a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)]),
                            1.0,
                            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 95),
                        );
                    }
                    if resp.drag_stopped()
                        && let (Some((pg, a)), Some(pos)) =
                            (doc.drag.take(), resp.interact_pointer_pos())
                        && pg == i
                    {
                        let b = frac(pos);
                        if (a.x - b.x).abs() * pw > 4.0 && (a.y - b.y).abs() * ph > 4.0 {
                            doc.undo.push(doc.hl.clone());
                            doc.redo.clear();
                            doc.hl.push(Hl {
                                page: i,
                                r: [a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)],
                                color: doc.mark.unwrap_or(0),
                            });
                            changed = true;
                        }
                    }
                }
                // Clic derecho sobre un resaltado: quitarlo.
                if resp.secondary_clicked()
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    let before = doc.hl.len();
                    let f = frac(pos);
                    if let Some(k) = doc.hl.iter().rposition(|h| {
                        h.page == i
                            && f.x >= h.r[0]
                            && f.x <= h.r[2]
                            && f.y >= h.r[1]
                            && f.y <= h.r[3]
                    }) {
                        doc.undo.push(doc.hl.clone());
                        doc.redo.clear();
                        doc.hl.remove(k);
                    }
                    changed |= doc.hl.len() != before;
                }
            }
        });
    if changed {
        save_hl(&doc.path, &doc.hl);
    }
    // Páginas lejanas: se sueltan las texturas para no acumular memoria.
    if doc.pages.len() > 10 {
        let cur = doc.cur as isize;
        doc.pages.retain(|k, _| (*k as isize - cur).abs() <= 4);
    }
    area
}
