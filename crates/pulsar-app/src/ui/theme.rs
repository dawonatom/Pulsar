//! Tema visual: misma paleta "zinc" de shadcn/ui y la tipografía Inter de la versión anterior.

use crate::i18n::tr;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Mesh, Rect, Shadow, Stroke,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

static DARK: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub struct Pal {
    /// Fondo principal (`--background`).
    pub bg: Color32,
    /// Fondo de la barra lateral (`--card`).
    pub sidebar: Color32,
    /// Texto principal (`--foreground`).
    pub text: Color32,
    /// Texto secundario (`--muted-foreground`).
    pub muted: Color32,
    /// Texto terciario / placeholders.
    pub faint: Color32,
    pub border: Color32,
    /// Hover suave (`accent/50`).
    pub hover: Color32,
    /// Seleccionado (`--accent`).
    pub selected: Color32,
    /// Azul para enlaces, casillas y foco.
    pub accent: Color32,
    pub code_bg: Color32,
    pub callout_bg: Color32,
    pub card: Color32,
    pub danger: Color32,
    /// Botón primario (`--primary`) y su texto.
    pub primary: Color32,
    pub primary_fg: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Un tema de color: su id (se guarda en los ajustes), si es oscuro y su paleta.
pub struct ThemeDef {
    pub id: &'static str,
    pub dark: bool,
    pub pal: Pal,
}

#[allow(clippy::too_many_arguments)]
const fn mk(
    bg: u32,
    sidebar: u32,
    text: u32,
    muted: u32,
    faint: u32,
    border: u32,
    hover: u32,
    selected: u32,
    accent: u32,
    code_bg: u32,
    callout_bg: u32,
    card: u32,
    danger: u32,
    primary: u32,
    primary_fg: u32,
) -> Pal {
    Pal {
        bg: hex(bg),
        sidebar: hex(sidebar),
        text: hex(text),
        muted: hex(muted),
        faint: hex(faint),
        border: hex(border),
        hover: hex(hover),
        selected: hex(selected),
        accent: hex(accent),
        code_bg: hex(code_bg),
        callout_bg: hex(callout_bg),
        card: hex(card),
        danger: hex(danger),
        primary: hex(primary),
        primary_fg: hex(primary_fg),
    }
}

pub const THEMES: [ThemeDef; 6] = [
    ThemeDef {
        id: "light",
        dark: false,
        pal: mk(
            0xFFFFFF, 0xFFFFFF, 0x09090B, 0x71717A, 0xA1A1AA, 0xE4E4E7, 0xF9F9FA, 0xF4F4F5,
            0x2563EB, 0xF4F4F5, 0xF4F4F5, 0xFFFFFF, 0xEF4444, 0x18181B, 0xFAFAFA,
        ),
    },
    ThemeDef {
        id: "notion-light",
        dark: false,
        pal: mk(
            0xFFFFFF, 0xF7F7F5, 0x37352F, 0x787774, 0xB4B4B0, 0xE9E9E7, 0xF1F1EF, 0xEBEBE9,
            0x2383E2, 0xF7F6F3, 0xF1F1EF, 0xFFFFFF, 0xE03E3E, 0x2383E2, 0xFFFFFF,
        ),
    },
    ThemeDef {
        id: "sepia",
        dark: false,
        pal: mk(
            0xFBF6EC, 0xF4EDDC, 0x433422, 0x7A6A55, 0xB5A68E, 0xE6DAC3, 0xF1E9D6, 0xEBE1CB,
            0xB45309, 0xF1E9D6, 0xF1E9D6, 0xFFFBF2, 0xC2410C, 0x433422, 0xFBF6EC,
        ),
    },
    ThemeDef {
        id: "notion-dark",
        dark: true,
        pal: mk(
            0x191919, 0x202020, 0xD4D4D4, 0x9B9B9B, 0x5F5F5F, 0x2F2F2F, 0x252525, 0x2C2C2C,
            0x2383E2, 0x252525, 0x252525, 0x252525, 0xFF7369, 0x2383E2, 0xFFFFFF,
        ),
    },
    ThemeDef {
        id: "zinc-dark",
        dark: true,
        pal: mk(
            0x09090B, 0x09090B, 0xFAFAFA, 0xA1A1AA, 0x52525B, 0x27272A, 0x18181B, 0x27272A,
            0x3B82F6, 0x18181B, 0x18181B, 0x09090B, 0xF87171, 0xFAFAFA, 0x18181B,
        ),
    },
    ThemeDef {
        id: "midnight",
        dark: true,
        pal: mk(
            0x0B1220, 0x0E1628, 0xE6EDF7, 0x93A4BD, 0x52627A, 0x1D2A44, 0x111C33, 0x18253F,
            0x5B9DFF, 0x111C33, 0x111C33, 0x0E1628, 0xF87171, 0xE6EDF7, 0x0B1220,
        ),
    },
];

/// Índices del tema elegido para el modo claro y para el oscuro.
static THEME_LIGHT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static THEME_DARK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(3);

/// Elige los temas por id (vacío o desconocido = el de por defecto). Devuelve si cambió algo.
pub fn choose(light: &str, dark: &str) -> bool {
    let find = |id: &str, dk: bool, def: usize| {
        THEMES
            .iter()
            .position(|t| t.dark == dk && t.id == id)
            .unwrap_or(def)
    };
    let (l, d) = (find(light, false, 0), find(dark, true, 3));
    let old = (
        THEME_LIGHT.swap(l, Ordering::Relaxed),
        THEME_DARK.swap(d, Ordering::Relaxed),
    );
    old != (l, d)
}

pub fn pal() -> Pal {
    let i = if DARK.load(Ordering::Relaxed) {
        THEME_DARK.load(Ordering::Relaxed)
    } else {
        THEME_LIGHT.load(Ordering::Relaxed)
    };
    THEMES[i.min(THEMES.len() - 1)].pal
}

static MOTION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// Nivel de animación: 0 sin animaciones, 1 normales, 2 suaves.
pub fn set_motion(ctx: &egui::Context, level: u8) {
    MOTION.store(level.min(2), Ordering::Relaxed);
    let t = anim_time(0.14);
    if ctx.style().animation_time != t {
        ctx.style_mut(|s| s.animation_time = t);
    }
}

/// Duración de una animación según el ajuste (0 = instantánea).
pub fn anim_time(base: f32) -> f32 {
    match MOTION.load(Ordering::Relaxed) {
        0 => 0.0,
        1 => base,
        _ => base * 1.7,
    }
}

/// Aparición/desaparición de ventanas emergentes: 0 cerrada, 1 abierta (con suavizado).
/// Con las animaciones desactivadas salta directamente.
pub fn pop_anim(ctx: &egui::Context, id: egui::Id, open: bool) -> f32 {
    let t = anim_time(0.16);
    if t == 0.0 {
        return if open { 1.0 } else { 0.0 };
    }
    let v = ctx.animate_bool_with_time(id.with("pop-anim"), open, t);
    egui::emath::easing::cubic_out(v)
}

/// Transición suave (0..1) del fondo al pasar el ratón.
pub fn hover_t(ui: &egui::Ui, id: egui::Id, hovered: bool) -> f32 {
    let t = anim_time(0.09);
    if t == 0.0 {
        return if hovered { 1.0 } else { 0.0 };
    }
    ui.ctx()
        .animate_bool_with_time(id.with("hover-anim"), hovered, t)
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
    let p = pal();
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.hover;
    v.code_bg_color = p.code_bg;
    v.override_text_color = Some(p.text);
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    let shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 120 } else { 28 }),
    };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(6);
        w.fg_stroke.color = p.text;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke.color = p.muted;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = p.selected;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = p.selected;
    v.widgets.hovered.bg_fill = p.selected;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.weak_bg_fill = p.border;
    v.widgets.active.bg_fill = p.border;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.expansion = 0.0;
    v.widgets.open.weak_bg_fill = p.selected;
    v.selection.bg_fill = p.accent.gamma_multiply(if dark { 0.45 } else { 0.22 });
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.text_cursor.stroke = Stroke::new(1.5, p.text);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.interaction.selectable_labels = false;
        use egui::{FontId, TextStyle};
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(11.5)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Heading, FontId::new(22.0, semibold())),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

/// Colores de etiquetas (equivalentes a STATUS_COLORS de Tailwind: gris, ámbar, naranja,
/// amarillo, verde, azul, morado, rosa, rojo).
const TAGS_LIGHT: [(u32, u32); 9] = [
    (0xF3F4F6, 0x4B5563),
    (0xFEF3C7, 0x92400E),
    (0xFFEDD5, 0xC2410C),
    (0xFEF9C3, 0xA16207),
    (0xDCFCE7, 0x15803D),
    (0xDBEAFE, 0x1D4ED8),
    (0xF3E8FF, 0x7E22CE),
    (0xFCE7F3, 0xBE185D),
    (0xFEE2E2, 0xB91C1C),
];
const TAGS_DARK: [(u32, u32); 9] = [
    (0x1F2937, 0xD1D5DB),
    (0x78350F, 0xFDE68A),
    (0x7C2D12, 0xFED7AA),
    (0x713F12, 0xFEF08A),
    (0x14532D, 0xBBF7D0),
    (0x1E3A8A, 0xBFDBFE),
    (0x581C87, 0xE9D5FF),
    (0x831843, 0xFBCFE8),
    (0x7F1D1D, 0xFECACA),
];

pub const TAG_COUNT: u8 = TAGS_LIGHT.len() as u8;

pub fn tag_colors(i: u8) -> (Color32, Color32) {
    let (bg, fg) = if is_dark() { TAGS_DARK } else { TAGS_LIGHT }[(i % TAG_COUNT) as usize];
    (hex(bg), hex(fg))
}

/// Color sólido de cada etiqueta (tono 500 de Tailwind), para gráficos y calendarios.
pub fn tag_solid(i: u8) -> Color32 {
    const S: [u32; 9] = [
        0x9CA3AF, 0xF59E0B, 0xF97316, 0xEAB308, 0x22C55E, 0x3B82F6, 0xA855F7, 0xEC4899, 0xEF4444,
    ];
    hex(S[(i % TAG_COUNT) as usize])
}

/// Los mismos degradados de la versión anterior (el último va en diagonal).
pub const GRADIENTS: [&[u32]; 10] = [
    &[0xFF7E5F, 0xFEB47B],
    &[0x00C6FF, 0x0072FF],
    &[0xF85032, 0xE73827],
    &[0x4FACFE, 0x00F2FE],
    &[0x43E97B, 0x38F9D7],
    &[0xFA709A, 0xFEE140],
    &[0xF6D365, 0xFDA085],
    &[0xC3CFE2, 0xC3CFE2],
    &[0x8A2387, 0xE94057, 0xF27121],
    &[0x111111, 0x333333],
];

/// Igual que `paint_gradient`, pero con las esquinas superiores redondeadas (radio `r`), para
/// portadas dentro de tarjetas. El color de cada vértice es exacto: se muestrea en columnas.
pub fn paint_gradient_top_rounded(painter: &egui::Painter, rect: Rect, idx: u8, r: f32) {
    let stops = GRADIENTS[idx as usize % GRADIENTS.len()];
    let diag = idx as usize % GRADIENTS.len() == 9;
    let r = r.min(rect.width() / 2.0).min(rect.height());
    let color_at = |x: f32, y: f32| -> Color32 {
        let u = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let v = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        if diag {
            return hex(stops[0]).lerp_to_gamma(hex(stops[1]), (u + v) / 2.0);
        }
        let n = stops.len();
        let f = u * (n - 1) as f32;
        let k = (f.floor() as usize).min(n - 2);
        hex(stops[k]).lerp_to_gamma(hex(stops[k + 1]), f - k as f32)
    };
    let mut xs: Vec<f32> = (0..stops.len())
        .map(|k| rect.left() + rect.width() * k as f32 / (stops.len() - 1) as f32)
        .collect();
    for k in 0..=10 {
        let d = r * k as f32 / 10.0;
        xs.push(rect.left() + d);
        xs.push(rect.right() - d);
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let top_y = |x: f32| -> f32 {
        let d = if x < rect.left() + r {
            rect.left() + r - x
        } else if x > rect.right() - r {
            x - (rect.right() - r)
        } else {
            return rect.top();
        };
        rect.top() + r - (r * r - d * d).max(0.0).sqrt()
    };
    let mut mesh = Mesh::default();
    for x in &xs {
        mesh.colored_vertex(egui::pos2(*x, top_y(*x)), color_at(*x, top_y(*x)));
        mesh.colored_vertex(egui::pos2(*x, rect.bottom()), color_at(*x, rect.bottom()));
    }
    for k in 0..(xs.len() as u32 - 1) {
        let i = k * 2;
        mesh.add_triangle(i, i + 1, i + 3);
        mesh.add_triangle(i, i + 3, i + 2);
    }
    painter.add(mesh);
}

pub fn paint_gradient(painter: &egui::Painter, rect: Rect, idx: u8) {
    let stops = GRADIENTS[idx as usize % GRADIENTS.len()];
    let mut mesh = Mesh::default();
    if idx as usize % GRADIENTS.len() == 9 {
        let (a, b) = (hex(stops[0]), hex(stops[1]));
        let mid = a.lerp_to_gamma(b, 0.5);
        mesh.colored_vertex(rect.left_top(), a);
        mesh.colored_vertex(rect.right_top(), mid);
        mesh.colored_vertex(rect.right_bottom(), b);
        mesh.colored_vertex(rect.left_bottom(), mid);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
    } else {
        let n = stops.len();
        for (k, c) in stops.iter().enumerate() {
            let x = rect.left() + rect.width() * k as f32 / (n - 1) as f32;
            mesh.colored_vertex(egui::pos2(x, rect.top()), hex(*c));
            mesh.colored_vertex(egui::pos2(x, rect.bottom()), hex(*c));
        }
        for k in 0..(n as u32 - 1) {
            let i = k * 2;
            mesh.add_triangle(i, i + 1, i + 3);
            mesh.add_triangle(i, i + 3, i + 2);
        }
    }
    painter.add(mesh);
}

/// Inter (empaquetada) + Segoe UI para lo que Inter no cubra + emoji y símbolos del sistema.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let put = |fonts: &mut FontDefinitions, name: &str, bytes: Vec<u8>| {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_owned(bytes)));
    };
    put(
        &mut fonts,
        "inter",
        include_bytes!("../../assets/fonts/Inter-Regular.ttf").to_vec(),
    );
    put(
        &mut fonts,
        "inter-medium",
        include_bytes!("../../assets/fonts/Inter-Medium.ttf").to_vec(),
    );
    put(
        &mut fonts,
        "inter-semibold",
        include_bytes!("../../assets/fonts/Inter-SemiBold.ttf").to_vec(),
    );
    put(
        &mut fonts,
        "inter-bold",
        include_bytes!("../../assets/fonts/Inter-Bold.ttf").to_vec(),
    );

    let dir =
        std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()))
            .join("Fonts");
    let mut sys = |name: &str, files: &[&str]| -> bool {
        for f in files {
            if let Ok(bytes) = std::fs::read(dir.join(f)) {
                put(&mut fonts, name, bytes);
                return true;
            }
        }
        false
    };
    let segoe = sys("segoe", &["segoeui.ttf"]);
    let emoji = sys("emoji", &["seguiemj.ttf"]);
    let symbols = sys("sym", &["seguisym.ttf"]);
    // Coreano, chino y japonés (kana/kanji): Inter no los trae y sin esto salen cuadros.
    let cjk: Vec<&str> = [
        ("cjk-ko", &["malgun.ttf"][..]),
        ("cjk-sc", &["msyh.ttc", "msyh.ttf", "simsun.ttc"]),
        (
            "cjk-ja",
            &["YuGothR.ttc", "yugothic.ttf", "meiryo.ttc", "msgothic.ttc"],
        ),
        ("cjk-tc", &["msjh.ttc", "mingliu.ttc"]),
    ]
    .into_iter()
    .filter_map(|(n, files)| sys(n, files).then_some(n))
    .collect();
    let mono = sys(
        "mono",
        &[
            "JetBrainsMonoNerdFontMono-Regular.ttf",
            "JetBrainsMono-Regular.ttf",
            "consola.ttf",
        ],
    );
    let mono_b = sys(
        "mono-bold",
        &[
            "JetBrainsMonoNerdFontMono-Bold.ttf",
            "JetBrainsMono-Bold.ttf",
            "consolab.ttf",
        ],
    );
    let serif = sys("serif", &["georgia.ttf"]);
    let serif_b = sys("serif-bold", &["georgiab.ttf"]);
    // Cambria Math (segunda cara de cambria.ttc): glifos matemáticos de las ecuaciones.
    let math = std::fs::read(dir.join("cambria.ttc")).is_ok_and(|bytes| {
        let mut fd = FontData::from_owned(bytes);
        fd.index = 1;
        fonts.font_data.insert("math".into(), Arc::new(fd));
        true
    });
    crate::math::set_font_available(math);

    let defaults_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let defaults_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    let mut fallback: Vec<String> = vec![];
    for (ok, n) in [(segoe, "segoe"), (emoji, "emoji"), (symbols, "sym")] {
        if ok {
            fallback.push(n.into());
        }
    }
    fallback.extend(cjk.iter().map(|s| s.to_string()));
    fallback.extend(defaults_prop);
    let chain = |first: &[(&str, bool)]| -> Vec<String> {
        let mut v: Vec<String> = first
            .iter()
            .filter(|(_, ok)| *ok)
            .map(|(n, _)| n.to_string())
            .collect();
        v.extend(fallback.iter().cloned());
        v
    };
    fonts
        .families
        .insert(FontFamily::Proportional, chain(&[("inter", true)]));
    fonts.families.insert(
        FontFamily::Name("medium".into()),
        chain(&[("inter-medium", true)]),
    );
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        chain(&[("inter-semibold", true)]),
    );
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        chain(&[("inter-bold", true)]),
    );
    fonts.families.insert(
        FontFamily::Name("serif".into()),
        chain(&[("serif", serif), ("inter", true)]),
    );
    fonts.families.insert(
        FontFamily::Name("serif-bold".into()),
        chain(&[
            ("serif-bold", serif_b),
            ("serif", serif),
            ("inter-bold", true),
        ]),
    );
    fonts.families.insert(
        FontFamily::Name("math".into()),
        chain(&[("math", math), ("serif", serif), ("inter", true)]),
    );
    let mut m: Vec<String> = if mono { vec!["mono".into()] } else { vec![] };
    m.extend(defaults_mono.iter().cloned());
    m.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, m);
    let mut mb: Vec<String> = if mono_b {
        vec!["mono-bold".into()]
    } else if mono {
        vec!["mono".into()]
    } else {
        vec![]
    };
    mb.extend(defaults_mono);
    mb.extend(fallback.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name("mono-bold".into()), mb);
    ctx.set_fonts(fonts);
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Familia normal y de títulos según el estilo de fuente de la página.
pub fn families(style: pulsar_core::FontStyle) -> (FontFamily, FontFamily) {
    match style {
        pulsar_core::FontStyle::Default => (FontFamily::Proportional, bold()),
        pulsar_core::FontStyle::Serif => (
            FontFamily::Name("serif".into()),
            FontFamily::Name("serif-bold".into()),
        ),
        pulsar_core::FontStyle::Mono => {
            (FontFamily::Monospace, FontFamily::Name("mono-bold".into()))
        }
    }
}

pub fn frame(fill: Color32, margin: i8, radius: u8) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::Margin::same(margin))
        .corner_radius(CornerRadius::same(radius))
}

/// Tarjeta con borde (`bg-card border rounded-lg`).
pub fn card(margin: i8) -> egui::Frame {
    let p = pal();
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(margin))
}

/// Botón primario (`bg-foreground text-background`).
pub fn primary_button(
    ui: &mut egui::Ui,
    icon: Option<egui::ImageSource<'static>>,
    text: &str,
) -> egui::Response {
    let p = pal();
    let label = egui::RichText::new(text)
        .color(p.primary_fg)
        .family(medium())
        .size(13.5);
    let b = match icon {
        Some(src) => {
            egui::Button::image_and_text(crate::icons::img(src, 15.0, p.primary_fg), label)
        }
        None => egui::Button::new(label),
    };
    ui.add(
        b.fill(p.primary)
            .corner_radius(CornerRadius::same(6))
            .min_size(egui::vec2(0.0, 34.0)),
    )
}

/// Botón secundario con borde (`variant="outline"`).
pub fn outline_button(
    ui: &mut egui::Ui,
    icon: Option<egui::ImageSource<'static>>,
    text: &str,
) -> egui::Response {
    let p = pal();
    let label = egui::RichText::new(text)
        .color(p.text)
        .family(medium())
        .size(13.5);
    let b = match icon {
        Some(src) => egui::Button::image_and_text(crate::icons::img(src, 15.0, p.text), label),
        None => egui::Button::new(label),
    };
    ui.add(
        b.fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(6))
            .min_size(egui::vec2(0.0, 34.0)),
    )
}

/// Etiqueta de color (pill) para opciones de selección.
pub fn pill(ui: &mut egui::Ui, text: &str, color: u8) -> egui::Response {
    let (bg, fg) = tag_colors(color);
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(7, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .color(fg)
                    .size(12.0)
                    .family(medium()),
            )
        })
        .response
}

/// Encabezado de sección en mayúsculas (`text-[10px] uppercase tracking-wider`).
pub fn section_label(text: &str) -> egui::RichText {
    egui::RichText::new(text.to_uppercase())
        .size(10.5)
        .family(semibold())
        .color(pal().muted)
        .extra_letter_spacing(0.8)
}

/// Tiempo relativo en español.
pub fn ago(ms: i64) -> String {
    let diff = (pulsar_core::now_ms() - ms).max(0) / 1000;
    match diff {
        0..=59 => tr("theme.just_now").into(),
        60..=3599 => crate::i18n::tr_args("theme.min_ago", &[("n0", (diff / 60).to_string())]),
        3600..=86_399 => crate::i18n::tr_args("theme.h_ago", &[("n0", (diff / 3600).to_string())]),
        _ => crate::i18n::tr_args("theme.d_ago", &[("n0", (diff / 86_400).to_string())]),
    }
}

/// El puntero está sobre la capa de este `ui` (no tapado por un menú o ventana encima).
/// Para los resaltados que se calculan a mano con la posición del ratón.
pub fn pointer_on(ui: &egui::Ui, pos: egui::Pos2) -> bool {
    ui.ctx().layer_id_at(pos).is_none_or(|l| l == ui.layer_id())
}
