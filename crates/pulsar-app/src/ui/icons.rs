//! Iconos Lucide (los mismos de la versión anterior) como SVG empaquetados en el binario.
#![allow(dead_code)] // set completo de iconos, no todos se usan todavía

use crate::theme::pal;
use eframe::egui::{self, Color32, ImageSource, Rect, Response, Sense, Ui, Vec2};

macro_rules! icons {
    ($($f:ident => $p:literal),* $(,)?) => {
        $(pub fn $f() -> ImageSource<'static> { egui::include_image!(concat!("../../assets/icons/", $p, ".svg")) })*
    };
}

icons! {
    search => "search", chevron_right => "chevron-right", chevron_down => "chevron-down", plus => "plus",
    more => "more-horizontal", star => "star", file_text => "file-text", layout_grid => "layout-grid",
    database => "database", settings => "settings", trash => "trash-2", command => "command", arrow_left => "arrow-left",
    image => "image", lock => "lock", unlock => "unlock", copy => "copy", copy_plus => "copy-plus", move_to => "corner-up-right",
    type_ => "type", maximize => "maximize-2", minimize => "minimize-2", check => "check", x => "x", upload => "upload",
    link => "link", sun => "sun", moon => "moon", bell => "bell", user => "user", grip => "grip-vertical", filter => "filter",
    sort => "arrow-up-down", eye => "eye", eye_off => "eye-off", table => "table", kanban => "kanban-square",
    gallery => "layout-list", list => "list", calendar => "calendar", hash => "hash", check_square => "check-square",
    circle_dot => "circle-dot", tags => "tags", arrow_up_right => "arrow-up-right", smile => "smile",
    external => "external-link", activity => "activity", clock => "clock", list_checks => "list-checks", arrow_up => "arrow-up",
    arrow_down => "arrow-down", panel_close => "panel-left-close", panel_open => "panel-left-open", shuffle => "shuffle",
    home => "home", note => "sticky-note",
    h1 => "heading-1", h2 => "heading-2", h3 => "heading-3", pilcrow => "pilcrow", list_ordered => "list-ordered",
    quote => "quote", lightbulb => "lightbulb", code => "code", minus => "minus", columns2 => "columns-2",
    columns3 => "columns-3", toggle => "list-collapse", text_cursor => "text-cursor",
    pie => "pie-chart", dashboard => "layout-dashboard", timeline => "gantt-chart", feed => "newspaper", map => "map",
    paperclip => "paperclip", phone => "phone", at => "at-sign", sigma => "sigma", button_click => "mouse-pointer-click",
    id_card => "id-card", map_pin => "map-pin", history => "history", user_plus => "user-plus", user_pen => "user-pen",
    users => "users", status => "circle-dashed", align_left => "align-left", bar_chart => "bar-chart",
    chevron_left => "chevron-left", sparkles => "sparkles", sliders => "sliders-horizontal", list_filter => "list-filter",
    corner_down_left => "corner-down-left", play => "play", pause => "pause", skip_back => "skip-back",
    skip_forward => "skip-forward", music => "music", flask => "flask-conical", heart => "heart", repeat => "repeat",
    volume => "volume-2", crop => "crop", reset => "rotate-ccw", paint_roller => "paint-roller",
    wrap_text => "wrap-text", arrow_right_to_line => "arrow-right-to-line",
    // Dibujados para Pulsar con el mismo estilo (tablero y grafo).
    frame => "pulsar-frame", mind_map => "pulsar-mind-map", pointer => "pulsar-pointer", spline => "pulsar-spline",
    elbow => "pulsar-elbow", straight => "pulsar-straight", pen => "pulsar-pen", marker => "pulsar-marker",
    eraser => "pulsar-eraser", sq => "pulsar-square", round_sq => "pulsar-round-square", circle => "pulsar-circle",
    parallelogram => "pulsar-parallelogram", cylinder => "pulsar-cylinder", hexagon => "pulsar-hexagon",
    document => "pulsar-document", diagram => "pulsar-diagram", align_tool => "pulsar-align",
    diamond => "pulsar-diamond", triangle => "pulsar-triangle", shapes => "pulsar-shapes", sticker => "pulsar-sticker",
    fit => "pulsar-fit", undo => "pulsar-undo", redo => "pulsar-redo", front => "pulsar-front", back => "pulsar-back",
    graph => "pulsar-graph", branch => "pulsar-branch", arrow_end => "pulsar-arrow-end", no_arrow => "pulsar-no-arrow",
}

/// Ajusta un rectángulo a la rejilla de píxeles físicos (tamaño entero y esquina en un
/// píxel). Un icono vectorial dibujado a medio píxel se remuestrea y se ve borroso.
pub fn snap(ppp: f32, rect: Rect) -> Rect {
    let w = (rect.width() * ppp).round().max(1.0);
    let h = (rect.height() * ppp).round().max(1.0);
    let c = rect.center();
    let x = (c.x * ppp - w / 2.0).round();
    let y = (c.y * ppp - h / 2.0).round();
    Rect::from_min_size(egui::pos2(x / ppp, y / ppp), Vec2::new(w / ppp, h / ppp))
}

pub fn paint(ui: &Ui, src: ImageSource<'static>, rect: Rect, color: Color32) {
    let rect = snap(ui.ctx().pixels_per_point(), rect);
    egui::Image::new(src).tint(color).paint_at(ui, rect);
}

/// Botón cuadrado solo con icono (estilo "ghost" de shadcn).
pub fn button(ui: &mut Ui, src: ImageSource<'static>, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size + 10.0), Sense::click());
    let p = pal();
    let t = crate::theme::hover_t(ui, resp.id, resp.hovered());
    if t > 0.0 {
        ui.painter()
            .rect_filled(rect, 6.0, p.selected.gamma_multiply(t));
    }
    let c = color.lerp_to_gamma(p.text, t);
    paint(
        ui,
        src,
        Rect::from_center_size(rect.center(), Vec2::splat(size)),
        c,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn img(src: ImageSource<'static>, size: f32, color: Color32) -> egui::Image<'static> {
    egui::Image::new(src)
        .tint(color)
        .fit_to_exact_size(Vec2::splat(size))
}

/// Elemento de menú: icono + texto a todo el ancho.
pub fn menu_item(
    ui: &mut Ui,
    src: ImageSource<'static>,
    text: &str,
    color: Option<Color32>,
) -> Response {
    let p = pal();
    let c = color.unwrap_or(p.text);
    let w = ui.available_width().max(180.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let t = crate::theme::hover_t(ui, resp.id, resp.hovered());
    if t > 0.0 {
        ui.painter().rect_filled(
            rect,
            6.0,
            if color.is_some() {
                p.danger.gamma_multiply(0.12 * t)
            } else {
                p.selected.gamma_multiply(t)
            },
        );
    }
    paint(
        ui,
        src,
        Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        if color.is_some() { c } else { p.muted },
    );
    ui.painter().text(
        egui::pos2(rect.left() + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(13.5),
        c,
    );
    resp
}
