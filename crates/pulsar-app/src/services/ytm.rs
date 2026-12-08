//! Puente experimental con ytm-rs (https://github.com/grapedjuice/ytm-rs).
//!
//! ytm-rs expone un control remoto por WebSocket en ws://127.0.0.1:26540 (hay que
//! activarlo en su configuración). Al conectar, y en cada cambio, envía un JSON con la
//! canción actual; acepta órdenes como `{"cmd":"toggle"}`. No hay que mandar cabecera
//! Origin (ytm-rs rechaza las conexiones que la traen, para que no entren páginas web).

use eframe::egui;
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const ADDR: &str = "127.0.0.1:26540";

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: String,
    pub playing: bool,
    pub liked: bool,
    pub shuffle: bool,
    pub repeat: String,
    /// 0..1
    pub volume: f64,
    /// Segundos.
    pub position: f64,
    pub duration: f64,
}

impl Track {
    /// Lee el estado que envía ytm-rs; tolera campos que falten o cambien de tipo.
    pub fn parse(text: &str) -> Option<Track> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let o = v.as_object()?;
        if !o.contains_key("title") && !o.contains_key("playing") {
            return None;
        }
        let s = |k: &str| match o.get(k) {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Null) | None => String::new(),
            Some(x) => x.to_string(),
        };
        let b = |k: &str| match o.get(k) {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
            Some(serde_json::Value::String(s)) => matches!(s.as_str(), "true" | "1" | "on"),
            _ => false,
        };
        let f = |k: &str| match o.get(k) {
            Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
            Some(serde_json::Value::String(s)) => s.parse().unwrap_or(0.0),
            _ => 0.0,
        };
        Some(Track {
            title: s("title"),
            artist: s("artist"),
            album: s("album"),
            cover_url: s("cover_url"),
            playing: b("playing"),
            liked: b("liked"),
            shuffle: b("shuffle"),
            repeat: s("repeat"),
            volume: f("volume"),
            position: f("position"),
            duration: f("duration"),
        })
    }

    pub fn has_song(&self) -> bool {
        !self.title.trim().is_empty()
    }
}

#[derive(Default)]
struct Shared {
    connected: bool,
    track: Option<Track>,
    /// Momento en que llegó el último estado (para avanzar la posición entre mensajes).
    at: Option<Instant>,
}

/// Conexión viva con ytm-rs. Al soltarla, el hilo se detiene.
pub struct Bridge {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<String>,
    stop: Arc<AtomicBool>,
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Bridge {
    pub fn start(ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (s, st) = (shared.clone(), stop.clone());
        std::thread::Builder::new()
            .name("ytm-bridge".into())
            .spawn(move || run(s, st, rx, ctx))
            .ok();
        Self { shared, tx, stop }
    }

    pub fn connected(&self) -> bool {
        self.shared.lock().map(|s| s.connected).unwrap_or(false)
    }

    pub fn track(&self) -> Option<Track> {
        self.shared.lock().ok()?.track.clone()
    }

    /// Posición actual estimada (segundos), avanzando sola mientras suena.
    pub fn position(&self) -> f64 {
        let Ok(s) = self.shared.lock() else {
            return 0.0;
        };
        let Some(t) = &s.track else { return 0.0 };
        let extra = match (t.playing, s.at) {
            (true, Some(at)) => at.elapsed().as_secs_f64(),
            _ => 0.0,
        };
        let pos = t.position + extra;
        if t.duration > 0.0 {
            pos.min(t.duration)
        } else {
            pos
        }
    }

    /// Envía una orden: toggle, next, prev, like, shuffle, repeat, volume_up, volume_down.
    pub fn send(&self, cmd: &str) {
        let _ = self.tx.send(serde_json::json!({ "cmd": cmd }).to_string());
        // Respuesta inmediata en la interfaz; ytm-rs confirma con su próximo estado.
        if cmd == "toggle"
            && let Ok(mut s) = self.shared.lock()
        {
            let pos = s.at.map(|a| a.elapsed().as_secs_f64()).unwrap_or(0.0);
            if let Some(t) = &mut s.track {
                if t.playing {
                    t.position += pos;
                }
                t.playing = !t.playing;
            }
            s.at = Some(Instant::now());
        }
    }

    pub fn set_volume(&self, v: f64) {
        let _ = self.tx.send(
            serde_json::json!({ "cmd": "set_volume", "value": v.clamp(0.0, 1.0) }).to_string(),
        );
    }
}

fn sleep_unless_stopped(stop: &AtomicBool, total: Duration) {
    let step = Duration::from_millis(100);
    let mut t = Duration::ZERO;
    while t < total && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(step);
        t += step;
    }
}

fn run(
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    rx: Receiver<String>,
    ctx: egui::Context,
) {
    let addr: SocketAddr = ADDR.parse().expect("dirección fija válida");
    while !stop.load(Ordering::Relaxed) {
        if let Ok(stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(600)) {
            // La petición se arma con la URL: solo Host, Upgrade y la clave, sin Origin.
            if let Ok((mut ws, _)) = tungstenite::client::client(format!("ws://{ADDR}/"), stream) {
                let _ = ws
                    .get_mut()
                    .set_read_timeout(Some(Duration::from_millis(120)));
                if let Ok(mut s) = shared.lock() {
                    s.connected = true;
                }
                log::info!("ytm-rs: conectado a ws://{ADDR}");
                ctx.request_repaint();
                // Órdenes que se pulsaron mientras no había conexión: se descartan.
                while rx.try_recv().is_ok() {}
                loop {
                    if stop.load(Ordering::Relaxed) {
                        let _ = ws.close(None);
                        return;
                    }
                    let mut failed = false;
                    while let Ok(cmd) = rx.try_recv() {
                        if ws.send(tungstenite::Message::Text(cmd.into())).is_err() {
                            failed = true;
                        }
                    }
                    if failed {
                        break;
                    }
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            if let Some(track) = Track::parse(t.as_str())
                                && let Ok(mut s) = shared.lock()
                            {
                                s.track = Some(track);
                                s.at = Some(Instant::now());
                                ctx.request_repaint();
                            }
                        }
                        Ok(tungstenite::Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e))
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(_) => break,
                    }
                }
            }
        }
        if let Ok(mut s) = shared.lock() {
            if s.connected {
                log::info!("ytm-rs: conexión perdida, se reintentará");
            }
            s.connected = false;
        }
        ctx.request_repaint();
        sleep_unless_stopped(&stop, Duration::from_secs(3));
    }
}

/// mm:ss
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_snapshot() {
        let t = Track::parse(
            r#"{"title":"Song","artist":"Band","album":"LP","cover_url":"https://x/y.jpg",
                "playing":true,"liked":false,"repeat":"all","shuffle":false,
                "volume":0.7,"position":42,"duration":200}"#,
        )
        .unwrap();
        assert_eq!(t.title, "Song");
        assert!(t.playing);
        assert_eq!(t.repeat, "all");
        assert_eq!(t.position, 42.0);
        assert!(Track::parse(r#"{"ok":true}"#).is_none());
        assert!(Track::parse("no json").is_none());
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(125.7), "2:05");
    }
}
