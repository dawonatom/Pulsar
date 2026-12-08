//! Google Calendar: inicio de sesión OAuth 2.0 (aplicación de escritorio con redirección local)
//! y lectura/escritura de eventos con la API de Calendar.
//!
//! Las credenciales (ID y secreto de cliente creados por el usuario en Google Cloud) y el token
//! de actualización se guardan en `%APPDATA%\Pulsar\google.json`. Todo el trabajo de red se hace
//! en hilos aparte y deja el resultado en un estado compartido que la interfaz consulta.

use crate::i18n::tr;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use serde_json::{Value as J, json};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration as StdDuration, Instant};

const AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const API: &str = "https://www.googleapis.com/calendar/v3";
const SCOPE: &str = "https://www.googleapis.com/auth/calendar";
/// Cada cuánto se vuelve a sincronizar sola.
const REFRESH_EVERY: StdDuration = StdDuration::from_secs(300);
/// Marca de "base de datos" para los eventos de Google dentro del calendario global.
pub const GOOGLE_DB: u64 = u64::MAX;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Creds {
    pub client_id: String,
    pub client_secret: String,
    pub refresh: String,
}

#[derive(Clone, Debug)]
pub struct CalInfo {
    pub id: String,
    pub name: String,
    pub rgb: [u8; 3],
    pub writable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GEvent {
    pub id: String,
    pub cal: String,
    pub title: String,
    pub date: NaiveDate,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    pub rgb: [u8; 3],
    pub writable: bool,
}

impl GEvent {
    /// Número estable para identificar el evento dentro del calendario (como "fila").
    pub fn key(&self) -> u64 {
        key_of(&self.cal, &self.id)
    }
}

pub fn key_of(cal: &str, id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (cal, id).hash(&mut h);
    h.finish()
}

#[derive(Default)]
struct Shared {
    creds: Creds,
    hidden: HashSet<String>,
    access: Option<(String, Instant)>,
    events: Vec<GEvent>,
    cals: Vec<CalInfo>,
    busy: bool,
    waiting: bool,
    cancel: bool,
    error: Option<String>,
    last: Option<Instant>,
}

#[derive(Clone)]
pub struct Gcal(Arc<Mutex<Shared>>);

static GCAL: OnceLock<Gcal> = OnceLock::new();

/// El servicio único de la aplicación.
pub fn get() -> Gcal {
    GCAL.get_or_init(|| {
        let g = Gcal(Arc::new(Mutex::new(Shared::default())));
        g.load();
        g
    })
    .clone()
}

fn path() -> std::path::PathBuf {
    pulsar_core::Workspace::default_dir().join("google.json")
}

// ---------------- utilidades ----------------

pub fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else if b[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form(pairs: &[(&str, &str)]) -> Vec<u8> {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&")
        .into_bytes()
}

pub fn auth_url(client_id: &str, port: u16, state: &str) -> String {
    format!(
        "{AUTH}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}",
        enc(client_id),
        enc(&format!("http://127.0.0.1:{port}")),
        enc(SCOPE),
        enc(state)
    )
}

/// Del primer renglón de la petición de redirección (`GET /?code=…&state=… HTTP/1.1`).
pub fn parse_redirect(line: &str) -> (Option<String>, Option<String>, Option<String>) {
    let q = line
        .split_whitespace()
        .nth(1)
        .and_then(|p| p.split_once('?'))
        .map(|x| x.1)
        .unwrap_or("");
    let get = |k: &str| {
        q.split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(a, _)| *a == k)
            .map(|(_, v)| dec(v))
    };
    (get("code"), get("state"), get("error"))
}

fn hex_rgb(s: &str) -> [u8; 3] {
    let h = s.trim_start_matches('#');
    if h.len() == 6
        && let Ok(v) = u32::from_str_radix(h, 16)
    {
        return [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    }
    [66, 133, 244]
}

fn http(req: ehttp::Request) -> Result<(u16, String), String> {
    let r = ehttp::fetch_blocking(&req).map_err(|e| {
        crate::i18n::tr_args("gcal.no_connection_to_google", &[("e", e.to_string())])
    })?;
    Ok((r.status, r.text().unwrap_or_default().to_string()))
}

fn post_form(url: &str, pairs: &[(&str, &str)]) -> ehttp::Request {
    let mut req = ehttp::Request::post(url, form(pairs));
    req.headers
        .insert("Content-Type", "application/x-www-form-urlencoded");
    req
}

fn bearer(mut req: ehttp::Request, token: &str) -> ehttp::Request {
    req.headers
        .insert("Authorization", format!("Bearer {token}"));
    req.headers.insert("Content-Type", "application/json");
    req
}

fn api_error(status: u16, body: &str) -> String {
    let msg = serde_json::from_str::<J>(body)
        .ok()
        .and_then(|j| j["error"]["message"].as_str().map(String::from))
        .unwrap_or_default();
    match status {
        401 | 403 if msg.is_empty() => tr("gcal.google_rejected_the_request_reconnect").into(),
        _ => crate::i18n::tr_args(
            "gcal.google_responded",
            &[("status", status.to_string()), ("msg", msg.to_string())],
        ),
    }
}

// ---------------- eventos ----------------

/// Hora local de un campo `start`/`end` de la API: (fecha, hora si no es de todo el día).
fn when(v: &J) -> Option<(NaiveDate, Option<NaiveTime>)> {
    if let Some(dt) = v["dateTime"].as_str() {
        let d = DateTime::parse_from_rfc3339(dt).ok()?.with_timezone(&Local);
        return Some((d.date_naive(), Some(d.time())));
    }
    let d = NaiveDate::parse_from_str(v["date"].as_str()?, "%Y-%m-%d").ok()?;
    Some((d, None))
}

/// Eventos de una respuesta de `events.list`. Los de todo el día que duran varios días se
/// reparten en un evento por día (hasta 31).
pub fn parse_events(j: &J, cal: &CalInfo) -> Vec<GEvent> {
    let mut out = vec![];
    for it in j["items"].as_array().into_iter().flatten() {
        if it["status"].as_str() == Some("cancelled") {
            continue;
        }
        let (Some(id), Some((d0, t0))) = (it["id"].as_str(), when(&it["start"])) else {
            continue;
        };
        let title = it["summary"]
            .as_str()
            .unwrap_or(tr("gcal.untitled"))
            .to_string();
        let end = when(&it["end"]);
        let mk = |date: NaiveDate, start, end| GEvent {
            id: id.to_string(),
            cal: cal.id.clone(),
            title: title.clone(),
            date,
            start,
            end,
            rgb: cal.rgb,
            writable: cal.writable,
        };
        match (t0, end) {
            (None, Some((d1, None))) => {
                // El fin de un evento de todo el día es exclusivo.
                let days = (d1 - d0).num_days().clamp(1, 31);
                for k in 0..days {
                    out.push(mk(d0 + Duration::days(k), None, None));
                }
            }
            (t, e) => out.push(mk(d0, t, e.and_then(|x| x.1))),
        }
    }
    out
}

fn rfc3339(d: NaiveDate, t: NaiveTime) -> String {
    Local
        .from_local_datetime(&d.and_time(t))
        .earliest()
        .map(|x| x.to_rfc3339())
        .unwrap_or_else(|| {
            NaiveDateTime::new(d, t)
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string()
        })
}

/// Cuerpo de la API para un evento (`start`/`end`).
pub fn event_body(
    title: &str,
    date: NaiveDate,
    start: Option<NaiveTime>,
    end: Option<NaiveTime>,
) -> J {
    match start {
        None => json!({
            "summary": title,
            "start": {"date": date.format("%Y-%m-%d").to_string()},
            "end": {"date": (date + Duration::days(1)).format("%Y-%m-%d").to_string()},
        }),
        Some(s) => {
            let e = end.filter(|e| *e > s).unwrap_or_else(|| {
                if s < NaiveTime::from_hms_opt(23, 0, 0).unwrap() {
                    s + Duration::hours(1)
                } else {
                    NaiveTime::from_hms_opt(23, 59, 0).unwrap()
                }
            });
            json!({
                "summary": title,
                "start": {"dateTime": rfc3339(date, s)},
                "end": {"dateTime": rfc3339(date, e)},
            })
        }
    }
}

// ---------------- estado y operaciones ----------------

impl Gcal {
    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn load(&self) {
        let Ok(t) = std::fs::read_to_string(path()) else {
            return;
        };
        let Ok(j) = serde_json::from_str::<J>(&t) else {
            return;
        };
        let mut s = self.lock();
        let g = |k: &str| j[k].as_str().unwrap_or_default().to_string();
        s.creds = Creds {
            client_id: g("client_id"),
            client_secret: g("client_secret"),
            refresh: g("refresh"),
        };
        s.hidden = j["hidden"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
    }

    fn save(s: &Shared) {
        let j = json!({
            "client_id": s.creds.client_id,
            "client_secret": s.creds.client_secret,
            "refresh": s.creds.refresh,
            "hidden": s.hidden.iter().collect::<Vec<_>>(),
        });
        if let Some(dir) = path().parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path(), serde_json::to_string_pretty(&j).unwrap_or_default());
    }

    pub fn creds(&self) -> Creds {
        self.lock().creds.clone()
    }

    pub fn set_app(&self, id: &str, secret: &str) {
        let mut s = self.lock();
        if s.creds.client_id != id.trim() || s.creds.client_secret != secret.trim() {
            s.creds.client_id = id.trim().into();
            s.creds.client_secret = secret.trim().into();
            Self::save(&s);
        }
    }

    pub fn connected(&self) -> bool {
        !self.lock().creds.refresh.is_empty()
    }

    pub fn waiting(&self) -> bool {
        self.lock().waiting
    }

    pub fn busy(&self) -> bool {
        self.lock().busy
    }

    pub fn error(&self) -> Option<String> {
        self.lock().error.clone()
    }

    pub fn calendars(&self) -> Vec<CalInfo> {
        self.lock().cals.clone()
    }

    pub fn is_visible(&self, cal: &str) -> bool {
        !self.lock().hidden.contains(cal)
    }

    pub fn set_visible(&self, cal: &str, on: bool) {
        let mut s = self.lock();
        if on {
            s.hidden.remove(cal);
        } else {
            s.hidden.insert(cal.into());
        }
        Self::save(&s);
    }

    /// Eventos de los calendarios visibles.
    pub fn events(&self) -> Vec<GEvent> {
        let s = self.lock();
        s.events
            .iter()
            .filter(|e| !s.hidden.contains(&e.cal))
            .cloned()
            .collect()
    }

    pub fn disconnect(&self) {
        let mut s = self.lock();
        s.creds.refresh.clear();
        s.access = None;
        s.events.clear();
        s.cals.clear();
        s.error = None;
        s.waiting = false;
        s.cancel = true;
        Self::save(&s);
    }

    pub fn cancel(&self) {
        let mut s = self.lock();
        s.cancel = true;
        s.waiting = false;
    }

    /// Abre el navegador para iniciar sesión y espera la redirección en un puerto local.
    pub fn connect(&self, ctx: &eframe::egui::Context) {
        let (id, secret) = {
            let mut s = self.lock();
            if s.waiting {
                return;
            }
            if s.creds.client_id.is_empty() || s.creds.client_secret.is_empty() {
                s.error = Some(tr("gcal.first_enter_the_client_id").into());
                return;
            }
            s.waiting = true;
            s.cancel = false;
            s.error = None;
            (s.creds.client_id.clone(), s.creds.client_secret.clone())
        };
        let me = self.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = me.sign_in(&id, &secret);
            {
                let mut s = me.lock();
                s.waiting = false;
                if let Err(e) = &r {
                    s.error = Some(e.clone());
                }
            }
            ctx.request_repaint();
            if r.is_ok() {
                me.sync_blocking(&ctx);
            }
        });
    }

    fn sign_in(&self, id: &str, secret: &str) -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| {
            crate::i18n::tr_args("gcal.could_not_open_the_local", &[("e", e.to_string())])
        })?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let state = format!(
            "{:x}{:x}",
            key_of("state", &format!("{:?}", Instant::now())),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let url = auth_url(id, port, &state);
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn();
        let started = Instant::now();
        let mut stream = loop {
            if self.lock().cancel {
                return Err(tr("gcal.sign_in_cancelled").into());
            }
            if started.elapsed() > StdDuration::from_secs(180) {
                return Err(tr("gcal.timed_out_waiting_for_google").into());
            }
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(_) => std::thread::sleep(StdDuration::from_millis(200)),
            }
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(StdDuration::from_secs(5)));
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap_or(0);
        let head = String::from_utf8_lossy(&buf[..n]).to_string();
        let (code, got_state, err) = parse_redirect(head.lines().next().unwrap_or(""));
        let ok = code.is_some() && got_state.as_deref() == Some(state.as_str()) && err.is_none();
        let body = if ok {
            tr("gcal.h2_done_h2_p_pulsar")
        } else {
            tr("gcal.h2_could_not_connect_h2")
        };
        let page = format!(
            "<html><head><meta charset=\"utf-8\"><title>Pulsar</title></head><body style=\"font-family:sans-serif;padding:40px\">{body}</body></html>"
        );
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
            page.len()
        );
        if let Some(e) = err {
            return Err(crate::i18n::tr_args(
                "gcal.google_returned_an_error",
                &[("e", e.to_string())],
            ));
        }
        let (Some(code), true) = (code, ok) else {
            return Err(tr("gcal.google_s_response_was_not").into());
        };
        let redirect = format!("http://127.0.0.1:{port}");
        let (status, text) = http(post_form(
            TOKEN,
            &[
                ("code", &code),
                ("client_id", id),
                ("client_secret", secret),
                ("redirect_uri", &redirect),
                ("grant_type", "authorization_code"),
            ],
        ))?;
        let j: J = serde_json::from_str(&text).map_err(|_| api_error(status, &text))?;
        let refresh = j["refresh_token"].as_str().ok_or_else(|| {
            j["error_description"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| tr("gcal.google_did_not_return_a").into())
        })?;
        let mut s = self.lock();
        s.creds.refresh = refresh.to_string();
        if let Some(a) = j["access_token"].as_str() {
            let secs = j["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60);
            s.access = Some((a.to_string(), Instant::now() + StdDuration::from_secs(secs)));
        }
        Self::save(&s);
        Ok(())
    }

    /// Token de acceso vigente (se renueva con el de actualización).
    fn token(&self) -> Result<String, String> {
        let creds = {
            let s = self.lock();
            if let Some((t, until)) = &s.access
                && Instant::now() < *until
            {
                return Ok(t.clone());
            }
            s.creds.clone()
        };
        if creds.refresh.is_empty() {
            return Err(tr("gcal.no_google_account_is_connected").into());
        }
        let (status, text) = http(post_form(
            TOKEN,
            &[
                ("client_id", &creds.client_id),
                ("client_secret", &creds.client_secret),
                ("refresh_token", &creds.refresh),
                ("grant_type", "refresh_token"),
            ],
        ))?;
        let j: J = serde_json::from_str(&text).map_err(|_| api_error(status, &text))?;
        let t = j["access_token"].as_str().ok_or_else(|| {
            if j["error"].as_str() == Some("invalid_grant") {
                tr("gcal.access_to_google_expired_or").to_string()
            } else {
                api_error(status, &text)
            }
        })?;
        let secs = j["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60);
        self.lock().access = Some((t.to_string(), Instant::now() + StdDuration::from_secs(secs)));
        Ok(t.to_string())
    }

    fn get_json(&self, token: &str, url: &str) -> Result<J, String> {
        let (st, body) = http(bearer(ehttp::Request::get(url), token))?;
        if !(200..300).contains(&st) {
            return Err(api_error(st, &body));
        }
        serde_json::from_str(&body).map_err(|e| e.to_string())
    }

    /// Sincroniza en un hilo (si no hay otra sincronización en curso).
    pub fn sync(&self, ctx: &eframe::egui::Context) {
        {
            let mut s = self.lock();
            if s.busy || s.creds.refresh.is_empty() {
                return;
            }
            s.busy = true;
        }
        let me = self.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || me.sync_inner(&ctx));
    }

    fn sync_blocking(&self, ctx: &eframe::egui::Context) {
        {
            let mut s = self.lock();
            if s.busy {
                return;
            }
            s.busy = true;
        }
        self.sync_inner(ctx);
    }

    /// Sincroniza sola si hace tiempo que no lo hace.
    pub fn maybe_sync(&self, ctx: &eframe::egui::Context) {
        let due = {
            let s = self.lock();
            !s.creds.refresh.is_empty()
                && !s.busy
                && s.error.is_none()
                && s.last.is_none_or(|t| t.elapsed() > REFRESH_EVERY)
        };
        if due {
            self.sync(ctx);
        }
    }

    fn sync_inner(&self, ctx: &eframe::egui::Context) {
        let r = (|| -> Result<(Vec<CalInfo>, Vec<GEvent>), String> {
            let token = self.token()?;
            let list = self.get_json(
                &token,
                &format!("{API}/users/me/calendarList?minAccessRole=reader"),
            )?;
            let cals: Vec<CalInfo> = list["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| {
                    Some(CalInfo {
                        id: c["id"].as_str()?.to_string(),
                        name: c["summaryOverride"]
                            .as_str()
                            .or(c["summary"].as_str())
                            .unwrap_or(tr("gcal.calendar"))
                            .to_string(),
                        rgb: hex_rgb(c["backgroundColor"].as_str().unwrap_or("")),
                        writable: matches!(c["accessRole"].as_str(), Some("owner" | "writer")),
                    })
                })
                .collect();
            let today = Local::now().date_naive();
            let from = (today - Duration::days(60)).and_hms_opt(0, 0, 0).unwrap();
            let to = (today + Duration::days(400)).and_hms_opt(0, 0, 0).unwrap();
            let utc = |d: NaiveDateTime| {
                Local
                    .from_local_datetime(&d)
                    .earliest()
                    .map(|x| {
                        x.with_timezone(&Utc)
                            .format("%Y-%m-%dT%H:%M:%SZ")
                            .to_string()
                    })
                    .unwrap_or_default()
            };
            let mut events = vec![];
            for c in &cals {
                let url = format!(
                    "{API}/calendars/{}/events?singleEvents=true&orderBy=startTime&maxResults=2500&timeMin={}&timeMax={}",
                    enc(&c.id),
                    enc(&utc(from)),
                    enc(&utc(to))
                );
                events.extend(parse_events(&self.get_json(&token, &url)?, c));
            }
            Ok((cals, events))
        })();
        {
            let mut s = self.lock();
            s.busy = false;
            s.last = Some(Instant::now());
            match r {
                Ok((c, e)) => {
                    s.cals = c;
                    s.events = e;
                    s.error = None;
                }
                Err(e) => s.error = Some(e),
            }
        }
        ctx.request_repaint();
    }

    /// Envía un cambio a Google en un hilo y vuelve a sincronizar.
    fn write(
        &self,
        ctx: &eframe::egui::Context,
        method: &'static str,
        url: String,
        body: Option<J>,
    ) {
        let me = self.clone();
        let ctx = ctx.clone();
        self.lock().busy = true;
        std::thread::spawn(move || {
            let r = (|| -> Result<(), String> {
                let token = me.token()?;
                let mut req = ehttp::Request::post(
                    &url,
                    body.map(|b| b.to_string().into_bytes()).unwrap_or_default(),
                );
                req.method = method.into();
                let (st, text) = http(bearer(req, &token))?;
                if (200..300).contains(&st) {
                    Ok(())
                } else {
                    Err(api_error(st, &text))
                }
            })();
            if let Err(e) = r {
                me.lock().error = Some(e);
            }
            me.lock().busy = false;
            me.sync_blocking(&ctx);
        });
    }

    pub fn create(
        &self,
        ctx: &eframe::egui::Context,
        cal: &str,
        title: &str,
        date: NaiveDate,
        start: Option<NaiveTime>,
        end: Option<NaiveTime>,
    ) {
        self.write(
            ctx,
            "POST",
            format!("{API}/calendars/{}/events", enc(cal)),
            Some(event_body(title, date, start, end)),
        );
    }

    pub fn update(&self, ctx: &eframe::egui::Context, e: &GEvent) {
        self.write(
            ctx,
            "PATCH",
            format!("{API}/calendars/{}/events/{}", enc(&e.cal), enc(&e.id)),
            Some(event_body(&e.title, e.date, e.start, e.end)),
        );
    }

    pub fn delete(&self, ctx: &eframe::egui::Context, cal: &str, id: &str) {
        self.write(
            ctx,
            "DELETE",
            format!("{API}/calendars/{}/events/{}", enc(cal), enc(id)),
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal() -> CalInfo {
        CalInfo {
            id: "primary".into(),
            name: "Yo".into(),
            rgb: [1, 2, 3],
            writable: true,
        }
    }

    #[test]
    fn redirect_and_urls() {
        let (c, s, e) = parse_redirect("GET /?state=abc&code=4%2F0AX-y HTTP/1.1");
        assert_eq!(c.as_deref(), Some("4/0AX-y"));
        assert_eq!(s.as_deref(), Some("abc"));
        assert!(e.is_none());
        let (c, _, e) = parse_redirect("GET /?error=access_denied&state=abc HTTP/1.1");
        assert!(c.is_none());
        assert_eq!(e.as_deref(), Some("access_denied"));
        let u = auth_url("id 1", 5555, "st");
        assert!(u.contains("client_id=id%201"));
        assert!(u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5555"));
        assert!(u.contains("access_type=offline"));
        assert_eq!(enc("a b/ñ"), "a%20b%2F%C3%B1");
    }

    #[test]
    fn parses_timed_and_all_day_events() {
        let j: J = serde_json::from_str(
            r#"{"items":[
              {"id":"a","summary":"Algebra","start":{"dateTime":"2026-10-26T14:00:00-05:00"},"end":{"dateTime":"2026-10-26T16:00:00-05:00"}},
              {"id":"b","summary":"Feriado","start":{"date":"2026-10-30"},"end":{"date":"2026-11-02"}},
              {"id":"c","status":"cancelled","start":{"date":"2026-10-30"},"end":{"date":"2026-10-31"}}
            ]}"#,
        )
        .unwrap();
        let ev = parse_events(&j, &cal());
        assert_eq!(ev.len(), 4); // 1 con hora + 3 días de todo el día
        assert_eq!(ev[0].title, "Algebra");
        assert!(ev[0].start.is_some() && ev[0].end.is_some());
        assert_eq!(ev[1].date, NaiveDate::from_ymd_opt(2026, 10, 30).unwrap());
        assert_eq!(ev[3].date, NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
        assert!(ev[1].start.is_none());
        assert_eq!(ev[1].rgb, [1, 2, 3]);
    }

    #[test]
    fn builds_event_bodies() {
        let d = NaiveDate::from_ymd_opt(2026, 3, 5).unwrap();
        let all = event_body("X", d, None, None);
        assert_eq!(all["start"]["date"], "2026-03-05");
        assert_eq!(all["end"]["date"], "2026-03-06");
        let t = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let timed = event_body("X", d, Some(t), None);
        assert!(
            timed["start"]["dateTime"]
                .as_str()
                .unwrap()
                .starts_with("2026-03-05T09:00:00")
        );
        assert!(
            timed["end"]["dateTime"]
                .as_str()
                .unwrap()
                .starts_with("2026-03-05T10:00:00")
        );
        assert_eq!(hex_rgb("#ff8000"), [255, 128, 0]);
    }
}
