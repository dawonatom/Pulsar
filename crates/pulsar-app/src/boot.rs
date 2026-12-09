//! Pantalla de carga: el espacio de trabajo se abre en otro hilo mientras se ve el logo,
//! y al terminar la app aparece con un fundido.

use crate::i18n::tr;
use crate::{App, theme};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, Vec2};
use pulsar_core::Workspace;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Tiempo mínimo con el logo (para que no sea un parpadeo) y duración del fundido.
const MIN_SPLASH: Duration = Duration::from_millis(550);
const FADE: f64 = 0.28;

pub struct Boot {
    rx: mpsc::Receiver<(Workspace, pulsar_core::pws::Syncer)>,
    app: Option<Box<App>>,
    started: Instant,
    ready_at: f64,
    /// Modo captura de la propia pantalla de carga (PULSAR_ROUTE=splash).
    shot_splash: Option<(String, u32)>,
    quick: bool,
}

/// Abre el espacio de trabajo y su archivo `.pws`. Si el `.pws` cambió desde fuera, se
/// recoge antes de cargar.
fn open_workspace() -> (Workspace, pulsar_core::pws::Syncer) {
    let root = Workspace::default_dir();
    let _ = std::fs::create_dir_all(&root);
    // En las capturas de prueba el .pws queda dentro de la carpeta temporal.
    let path = if std::env::var("PULSAR_SHOT").is_ok() {
        root.join("shot.pws")
    } else {
        pulsar_core::pws::configured_path(&root)
    };
    let sync = pulsar_core::pws::Syncer::open(&root, &path);
    (Workspace::open(root), sync)
}

impl Boot {
    pub fn start(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let t = Instant::now();
            let (ws, sync) = open_workspace();
            log::info!(
                "Espacio cargado en {} ms ({} páginas, {} bases de datos)",
                t.elapsed().as_millis(),
                ws.notes.len(),
                ws.databases.len()
            );
            let _ = tx.send((ws, sync));
            c.request_repaint();
        });
        let shot = std::env::var("PULSAR_SHOT").ok();
        let splash = std::env::var("PULSAR_ROUTE").is_ok_and(|r| r == "splash");
        Boot {
            rx,
            app: None,
            started: Instant::now(),
            ready_at: 0.0,
            shot_splash: shot.clone().filter(|_| splash).map(|p| (p, 0)),
            // En las capturas de prueba no hace falta esperar al logo.
            quick: shot.is_some() && !splash,
        }
    }
}

impl eframe::App for Boot {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(app) = &mut self.app {
            app.raw_input_hook(ctx, raw);
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        if self.app.is_none()
            && self.shot_splash.is_none()
            && (self.quick || self.started.elapsed() >= MIN_SPLASH)
        {
            let ws = match self.rx.try_recv() {
                Ok(ws) => Some(ws),
                Err(mpsc::TryRecvError::Empty) => None,
                // El hilo falló: se intenta aquí para que el error quede registrado.
                Err(mpsc::TryRecvError::Disconnected) => Some(open_workspace()),
            };
            if let Some((ws, sync)) = ws {
                theme::choose(&ws.settings.theme_light, &ws.settings.theme_dark);
                theme::apply(ctx, ws.settings.dark);
                self.app = Some(Box::new(App::new(ws, sync)));
                self.ready_at = now;
            }
        }

        if let Some(app) = &mut self.app {
            app.update(ctx, frame);
            // Reproductores incrustados: se colocan tras dibujar todo (ver webview.rs).
            let parent = {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                frame.window_handle().ok().and_then(|h| match h.as_raw() {
                    RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                    _ => None,
                })
            };
            crate::webview::inline::end_frame(ctx, parent);
            let t = ((now - self.ready_at) / FADE) as f32;
            if t < 1.0 && !self.quick {
                paint(ctx, 1.0 - egui::emath::easing::cubic_in_out(t), now);
                ctx.request_repaint();
            }
            return;
        }

        paint(ctx, 1.0, now);
        ctx.request_repaint();

        if let Some((path, frame_n)) = &mut self.shot_splash {
            *frame_n += 1;
            if *frame_n == 30 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = img {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ =
                    image::save_buffer(&*path, &bytes, w as u32, h as u32, image::ColorType::Rgba8);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// Dibuja el logo, el nombre y una barra de progreso que va y viene, con opacidad `a`.
fn paint(ctx: &egui::Context, a: f32, time: f64) {
    let dark = ctx.system_theme() != Some(egui::Theme::Light);
    let (bg, text, muted, track) = if dark {
        (
            Color32::from_rgb(0x19, 0x19, 0x19),
            Color32::from_rgb(0xEC, 0xEC, 0xEC),
            Color32::from_rgb(0x8A, 0x8A, 0x8A),
            Color32::from_rgb(0x2C, 0x2C, 0x2C),
        )
    } else {
        (
            Color32::WHITE,
            Color32::from_rgb(0x37, 0x35, 0x2F),
            Color32::from_rgb(0x91, 0x8F, 0x8A),
            Color32::from_rgb(0xEC, 0xEC, 0xEA),
        )
    };
    let fade = |c: Color32| c.gamma_multiply(a);
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("splash"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_exact_size(screen.size(), egui::Sense::click());
            draw(ui, screen, time, fade, (bg, text, muted, track));
        });
}

fn draw(
    ui: &egui::Ui,
    screen: Rect,
    time: f64,
    fade: impl Fn(Color32) -> Color32,
    (bg, text, muted, track): (Color32, Color32, Color32, Color32),
) {
    let painter = ui.painter();
    painter.rect_filled(screen, 0.0, fade(bg));

    let c = screen.center() - Vec2::new(0.0, 30.0);
    let pulse = 1.0 + 0.035 * ((time * 2.6).sin() as f32);
    let size = 104.0 * pulse;
    egui::Image::new(egui::include_image!("../assets/icon.png"))
        .tint(fade(Color32::WHITE))
        .paint_at(ui, Rect::from_center_size(c, Vec2::splat(size)));
    painter.text(
        c + Vec2::new(0.0, 76.0),
        Align2::CENTER_CENTER,
        "Pulsar",
        FontId::new(24.0, theme::semibold()),
        fade(text),
    );
    painter.text(
        c + Vec2::new(0.0, 104.0),
        Align2::CENTER_CENTER,
        tr("boot.opening_your_workspace"),
        FontId::proportional(13.0),
        fade(muted),
    );
    // Barra indeterminada.
    let w = 140.0;
    let y = c.y + 132.0;
    let x0 = c.x - w / 2.0;
    painter.line_segment(
        [egui::pos2(x0, y), egui::pos2(x0 + w, y)],
        Stroke::new(3.0, fade(track)),
    );
    let k = ((time * 0.9).fract()) as f32;
    let seg = 46.0;
    let from = (x0 - seg + (w + seg) * k).max(x0);
    let to = (x0 + (w + seg) * k).min(x0 + w);
    if to > from {
        painter.line_segment(
            [egui::pos2(from, y), egui::pos2(to, y)],
            Stroke::new(3.0, fade(Color32::from_rgb(0x3B, 0x82, 0xF6))),
        );
    }
}
