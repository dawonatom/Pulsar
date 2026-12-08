//! Reproductor de ytm-rs (experimental): mini reproductor de la barra superior y
//! ventana flotante con los controles completos.

use crate::database::paint_image_cropped;
use crate::i18n::tr;
use crate::icons;
use crate::sidebar::Ev;
use crate::theme::{self, pal};
use crate::ytm::{self, Bridge, Track};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, Sense, Stroke, Ui, Vec2,
    text::LayoutJob,
};
use std::time::Duration;

fn one_line(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

/// Portada de la canción, o una nota musical si no hay.
fn cover(ui: &Ui, rect: Rect, t: Option<&Track>, radius: u8) {
    let p = pal();
    let url = t.map(|t| t.cover_url.as_str()).unwrap_or("");
    if url.is_empty() || !paint_image_cropped(ui, rect, url.to_string(), CornerRadius::same(radius))
    {
        ui.painter().rect_filled(rect, radius, p.selected);
        icons::paint(
            ui,
            icons::music(),
            Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.42)),
            p.faint,
        );
    }
}

/// Botón de icono dibujado en `rect`.
fn icon_btn(
    ui: &mut Ui,
    id: egui::Id,
    rect: Rect,
    icon: egui::ImageSource<'static>,
    size: f32,
    color: Color32,
    enabled: bool,
) -> egui::Response {
    let p = pal();
    let r = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled && r.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.selected);
    }
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(size)),
        if enabled {
            color
        } else {
            color.gamma_multiply(0.4)
        },
    );
    if enabled {
        r.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        r
    }
}

/// Mini reproductor de la barra superior (sustituye al botón de tema).
pub fn mini(ui: &mut Ui, b: &Bridge, ev: &mut Vec<Ev>) {
    let p = pal();
    let t = b.track();
    let connected = b.connected();
    let song = t.as_ref().filter(|t| t.has_song());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(256.0, 40.0), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    ui.painter().rect(
        rect,
        8.0,
        if hovered { p.hover } else { p.bg },
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );

    let art = Rect::from_min_size(rect.min + Vec2::new(6.0, 6.0), Vec2::splat(28.0));
    cover(ui, art, song, 5);

    // Controles a la derecha: anterior, reproducir/pausar, siguiente.
    let enabled = connected && song.is_some();
    let bw = 26.0;
    let next = Rect::from_min_size(
        egui::pos2(rect.right() - 6.0 - bw, rect.center().y - bw / 2.0),
        Vec2::splat(bw),
    );
    let play = next.translate(Vec2::new(-bw - 2.0, 0.0));
    let prev = play.translate(Vec2::new(-bw - 2.0, 0.0));
    let playing = song.is_some_and(|t| t.playing);
    if icon_btn(
        ui,
        egui::Id::new("ytm-prev"),
        prev,
        icons::skip_back(),
        13.0,
        p.text,
        enabled,
    )
    .on_hover_text(tr("player.previous"))
    .clicked()
    {
        ev.push(Ev::Player("prev"));
    }
    if icon_btn(
        ui,
        egui::Id::new("ytm-play"),
        play,
        if playing {
            icons::pause()
        } else {
            icons::play()
        },
        14.0,
        p.text,
        enabled,
    )
    .on_hover_text(if playing {
        tr("player.pause")
    } else {
        tr("player.play")
    })
    .clicked()
    {
        ev.push(Ev::Player("toggle"));
    }
    if icon_btn(
        ui,
        egui::Id::new("ytm-next"),
        next,
        icons::skip_forward(),
        13.0,
        p.text,
        enabled,
    )
    .on_hover_text(tr("player.next"))
    .clicked()
    {
        ev.push(Ev::Player("next"));
    }

    // Título y artista; al pulsar se abre el reproductor.
    let tx = art.right() + 9.0;
    let tw = prev.left() - 6.0 - tx;
    let (title, sub) = match (connected, song) {
        (true, Some(t)) => (t.title.clone(), t.artist.clone()),
        (true, None) => (
            "ytm-rs".to_string(),
            tr("player.nothing_playing").to_string(),
        ),
        (false, _) => ("ytm-rs".to_string(), tr("player.offline").to_string()),
    };
    let g = one_line(ui, &title, FontId::new(12.5, theme::semibold()), p.text, tw);
    ui.painter()
        .galley(egui::pos2(tx, rect.top() + 6.0), g, p.text);
    let g = one_line(ui, &sub, FontId::proportional(11.0), p.muted, tw);
    ui.painter()
        .galley(egui::pos2(tx, rect.top() + 22.0), g, p.muted);
    let open = Rect::from_min_max(rect.min, egui::pos2(prev.left() - 2.0, rect.bottom()));
    if ui
        .interact(open, egui::Id::new("ytm-open"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr("player.open_player"))
        .clicked()
    {
        ev.push(Ev::OpenPlayer);
    }

    // Progreso, como una línea fina al pie.
    if let Some(t) = song
        && t.duration > 0.0
    {
        let f = (b.position() / t.duration).clamp(0.0, 1.0) as f32;
        let y = rect.bottom() - 1.5;
        let x0 = rect.left() + 8.0;
        let x1 = rect.right() - 8.0;
        ui.painter().hline(x0..=x1, y, Stroke::new(2.0, p.border));
        ui.painter()
            .hline(x0..=egui::lerp(x0..=x1, f), y, Stroke::new(2.0, p.accent));
        if t.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }
}

/// Ventana del reproductor dentro de la app.
pub fn window(ctx: &egui::Context, b: &Bridge, open: &mut bool) {
    let p = pal();
    let t = b.track();
    let connected = b.connected();
    let song = t.as_ref().filter(|t| t.has_song());
    let screen = ctx.screen_rect();
    let frame = egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(14)
        .inner_margin(18)
        .shadow(egui::Shadow {
            offset: [0, 10],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(70),
        });
    let mut close = false;
    egui::Window::new(tr("player.player"))
        .id(egui::Id::new("ytm-player"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .frame(frame)
        .pivot(Align2::RIGHT_TOP)
        .default_pos(egui::pos2(screen.right() - 70.0, 64.0))
        .show(ctx, |ui| {
            let w = 300.0;
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;

            // Cabecera.
            let (head, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
            ui.painter().text(
                egui::pos2(head.left(), head.center().y),
                Align2::LEFT_CENTER,
                tr("player.player"),
                FontId::new(13.5, theme::semibold()),
                p.text,
            );
            let dot = egui::pos2(head.left() + 96.0, head.center().y);
            ui.painter().circle_filled(
                dot,
                3.5,
                if connected {
                    Color32::from_rgb(0x22, 0xC5, 0x5E)
                } else {
                    p.faint
                },
            );
            ui.painter().text(
                dot + Vec2::new(8.0, 0.0),
                Align2::LEFT_CENTER,
                if connected {
                    "ytm-rs"
                } else {
                    tr("player.disconnected")
                },
                FontId::proportional(11.5),
                p.faint,
            );
            let x = Rect::from_center_size(
                egui::pos2(head.right() - 10.0, head.center().y),
                Vec2::splat(24.0),
            );
            if icon_btn(
                ui,
                egui::Id::new("ytm-close"),
                x,
                icons::x(),
                14.0,
                p.muted,
                true,
            )
            .clicked()
            {
                close = true;
            }
            ui.add_space(12.0);

            // Portada.
            let (art, _) = ui.allocate_exact_size(Vec2::splat(w), Sense::hover());
            cover(ui, art, song, 12);
            ui.add_space(16.0);

            // Título.
            let (title, sub) = match song {
                Some(t) => {
                    let mut sub = t.artist.clone();
                    if !t.album.is_empty() {
                        sub = format!("{sub} · {}", t.album);
                    }
                    (t.title.clone(), sub)
                }
                None if connected => (
                    tr("player.nothing_playing").to_string(),
                    tr("player.pick_something_in_ytm_rs").to_string(),
                ),
                None => (
                    tr("player.no_connection_to_ytm_rs").to_string(),
                    String::new(),
                ),
            };
            let mut job =
                LayoutJob::simple(title, FontId::new(17.0, theme::bold()), p.text, w - 34.0);
            job.wrap.max_rows = 2;
            job.wrap.overflow_character = Some('…');
            let g = ui.painter().layout_job(job);
            let (trect, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y), Sense::hover());
            ui.painter().galley(trect.min, g, p.text);
            // Me gusta, a la derecha del título.
            let liked = song.is_some_and(|t| t.liked);
            let heart = Rect::from_center_size(
                egui::pos2(trect.right() - 12.0, trect.top() + 11.0),
                Vec2::splat(26.0),
            );
            let red = Color32::from_rgb(0xEF, 0x44, 0x44);
            if icon_btn(
                ui,
                egui::Id::new("ytm-like"),
                heart,
                icons::heart(),
                15.0,
                if liked { red } else { p.muted },
                connected && song.is_some(),
            )
            .on_hover_text(if liked {
                tr("player.remove_from_liked")
            } else {
                tr("player.like")
            })
            .clicked()
            {
                b.send("like");
            }
            if !sub.is_empty() {
                ui.add_space(4.0);
                let g = one_line(ui, &sub, FontId::proportional(13.0), p.muted, w);
                let (r, _) = ui.allocate_exact_size(Vec2::new(w, g.size().y), Sense::hover());
                ui.painter().galley(r.min, g, p.muted);
            }
            ui.add_space(16.0);

            // Progreso (ytm-rs no permite saltar desde fuera: solo se muestra).
            let pos = b.position();
            let dur = song.map(|t| t.duration).unwrap_or(0.0);
            let (bar, _) = ui.allocate_exact_size(Vec2::new(w, 4.0), Sense::hover());
            ui.painter().rect_filled(bar, 2.0, p.selected);
            if dur > 0.0 {
                let f = (pos / dur).clamp(0.0, 1.0) as f32;
                let fill = Rect::from_min_max(
                    bar.min,
                    egui::pos2(egui::lerp(bar.x_range(), f), bar.bottom()),
                );
                ui.painter().rect_filled(fill, 2.0, p.text);
            }
            ui.add_space(6.0);
            let (times, _) = ui.allocate_exact_size(Vec2::new(w, 14.0), Sense::hover());
            let tf = FontId::proportional(11.0);
            ui.painter().text(
                times.left_center(),
                Align2::LEFT_CENTER,
                ytm::clock(pos),
                tf.clone(),
                p.faint,
            );
            ui.painter().text(
                times.right_center(),
                Align2::RIGHT_CENTER,
                ytm::clock(dur),
                tf,
                p.faint,
            );
            ui.add_space(12.0);

            // Controles.
            let enabled = connected && song.is_some();
            let (row, _) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::hover());
            let c = row.center();
            let shuffle_on = song.is_some_and(|t| t.shuffle);
            let repeat = song.map(|t| t.repeat.as_str()).unwrap_or("off");
            let small = |dx: f32| Rect::from_center_size(c + Vec2::new(dx, 0.0), Vec2::splat(34.0));
            if icon_btn(
                ui,
                egui::Id::new("ytm-shuffle"),
                small(-128.0),
                icons::shuffle(),
                16.0,
                if shuffle_on { p.accent } else { p.muted },
                enabled,
            )
            .on_hover_text(tr("player.shuffle"))
            .clicked()
            {
                b.send("shuffle");
            }
            if icon_btn(
                ui,
                egui::Id::new("ytm-wprev"),
                small(-64.0),
                icons::skip_back(),
                19.0,
                p.text,
                enabled,
            )
            .on_hover_text(tr("player.previous"))
            .clicked()
            {
                b.send("prev");
            }
            let big = Rect::from_center_size(c, Vec2::splat(50.0));
            let r = ui.interact(
                big,
                egui::Id::new("ytm-wplay"),
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let fill = if !enabled {
                p.selected
            } else if r.hovered() {
                p.text.gamma_multiply(0.85)
            } else {
                p.text
            };
            ui.painter().circle_filled(c, 25.0, fill);
            let playing = song.is_some_and(|t| t.playing);
            icons::paint(
                ui,
                if playing {
                    icons::pause()
                } else {
                    icons::play()
                },
                Rect::from_center_size(
                    c + Vec2::new(if playing { 0.0 } else { 1.5 }, 0.0),
                    Vec2::splat(20.0),
                ),
                if enabled { p.bg } else { p.faint },
            );
            if enabled && r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                b.send("toggle");
            }
            if icon_btn(
                ui,
                egui::Id::new("ytm-wnext"),
                small(64.0),
                icons::skip_forward(),
                19.0,
                p.text,
                enabled,
            )
            .on_hover_text(tr("player.next"))
            .clicked()
            {
                b.send("next");
            }
            let rr = small(128.0);
            if icon_btn(
                ui,
                egui::Id::new("ytm-repeat"),
                rr,
                icons::repeat(),
                16.0,
                if repeat == "off" { p.muted } else { p.accent },
                enabled,
            )
            .on_hover_text(match repeat {
                "all" => tr("player.repeat_all"),
                "one" => tr("player.repeat_one"),
                _ => tr("player.repeat_off"),
            })
            .clicked()
            {
                b.send("repeat");
            }
            if repeat == "one" {
                ui.painter().text(
                    rr.center() + Vec2::new(8.0, -8.0),
                    Align2::CENTER_CENTER,
                    "1",
                    FontId::new(9.0, theme::bold()),
                    p.accent,
                );
            }
            ui.add_space(10.0);

            // Volumen.
            let vol_id = egui::Id::new("ytm-vol-drag");
            let mut vol = ui
                .ctx()
                .data(|d| d.get_temp::<f64>(vol_id))
                .or(song.map(|t| t.volume))
                .unwrap_or(1.0);
            let (vr, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
            icons::paint(
                ui,
                icons::volume(),
                Rect::from_center_size(
                    egui::pos2(vr.left() + 8.0, vr.center().y),
                    Vec2::splat(15.0),
                ),
                p.muted,
            );
            let track = Rect::from_min_max(
                egui::pos2(vr.left() + 28.0, vr.center().y - 2.0),
                egui::pos2(vr.right() - 40.0, vr.center().y + 2.0),
            );
            let hit = track.expand2(Vec2::new(4.0, 8.0));
            let r = ui.interact(
                hit,
                egui::Id::new("ytm-vol"),
                if enabled {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            );
            if let Some(pp) = r.interact_pointer_pos()
                && (r.dragged() || r.clicked())
            {
                vol = ((pp.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
                ui.ctx().data_mut(|d| d.insert_temp(vol_id, vol));
            }
            if r.drag_stopped() || r.clicked() {
                b.set_volume(vol);
                ui.ctx().data_mut(|d| d.remove::<f64>(vol_id));
            }
            ui.painter().rect_filled(track, 2.0, p.selected);
            let vx = egui::lerp(track.x_range(), vol as f32);
            ui.painter().rect_filled(
                Rect::from_min_max(track.min, egui::pos2(vx, track.bottom())),
                2.0,
                if enabled { p.muted } else { p.faint },
            );
            if enabled && (r.hovered() || r.dragged()) {
                ui.painter()
                    .circle_filled(egui::pos2(vx, track.center().y), 6.0, p.text);
            }
            ui.painter().text(
                egui::pos2(vr.right(), vr.center().y),
                Align2::RIGHT_CENTER,
                format!("{}%", (vol * 100.0).round()),
                FontId::proportional(11.0),
                p.faint,
            );

            // Ayuda si no hay conexión.
            if !connected {
                ui.add_space(14.0);
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_width(w - 24.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            egui::RichText::new(tr("player.ytm_rs_not_found"))
                                .size(12.5)
                                .family(theme::semibold()),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(tr("player.open_ytm_rs_and_turn"))
                                    .size(12.0)
                                    .color(p.muted),
                            )
                            .wrap(),
                        );
                    });
            }
            if song.is_some_and(|t| t.playing) {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        });
    if close
        || ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|m| m.focused().is_none())
    {
        *open = false;
    }
}
