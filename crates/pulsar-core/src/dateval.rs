//! Valor de una propiedad de fecha: inicio, fin opcional, hora opcional y recordatorio.
//!
//! Se guarda como texto, compatible con lo que ya había (`2026-12-07`, `2026-12-07 09:30`):
//! `inicio[/fin][@minutos]`, donde cada fecha es `AAAA-MM-DD` o `AAAA-MM-DD HH:MM` y
//! `@minutos` es la antelación del recordatorio. Quien solo lee los 10 primeros caracteres
//! sigue viendo la fecha de inicio.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DateVal {
    pub start: Option<NaiveDate>,
    pub start_time: Option<NaiveTime>,
    pub end: Option<NaiveDate>,
    pub end_time: Option<NaiveTime>,
    /// Minutos de antelación del recordatorio (0 = a la hora del evento).
    pub remind: Option<u32>,
}

fn parse_one(s: &str) -> Option<(NaiveDate, Option<NaiveTime>)> {
    let s = s.trim();
    let d = NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()?;
    let t = s
        .get(10..)
        .map(|r| r.trim_start_matches(['T', ' ']))
        .and_then(|r| NaiveTime::parse_from_str(r.get(..5)?, "%H:%M").ok());
    Some((d, t))
}

fn fmt_one(d: NaiveDate, t: Option<NaiveTime>) -> String {
    match t {
        Some(t) => format!("{} {}", d.format("%Y-%m-%d"), t.format("%H:%M")),
        None => d.format("%Y-%m-%d").to_string(),
    }
}

impl DateVal {
    pub fn parse(s: &str) -> Self {
        let (body, remind) = match s.rsplit_once('@') {
            Some((b, m)) => match m.trim().parse::<u32>() {
                Ok(m) => (b, Some(m)),
                Err(_) => (s, None),
            },
            None => (s, None),
        };
        let (a, b) = match body.split_once('/') {
            Some((a, b)) => (a, Some(b)),
            None => (body, None),
        };
        let start = parse_one(a);
        let end = b.and_then(parse_one);
        Self {
            start: start.map(|x| x.0),
            start_time: start.and_then(|x| x.1),
            end: end.map(|x| x.0),
            end_time: end.and_then(|x| x.1),
            remind,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.start.is_none()
    }

    pub fn has_time(&self) -> bool {
        self.start_time.is_some() || self.end_time.is_some()
    }

    pub fn to_text(&self) -> String {
        let Some(s) = self.start else {
            return String::new();
        };
        let mut out = fmt_one(s, self.start_time);
        if let Some(e) = self.end {
            out.push('/');
            out.push_str(&fmt_one(e, self.end_time));
        }
        if let Some(m) = self.remind {
            out.push_str(&format!("@{m}"));
        }
        out
    }

    /// Momento exacto del inicio (a las 00:00 si no hay hora).
    pub fn start_dt(&self) -> Option<NaiveDateTime> {
        Some(
            self.start?
                .and_time(self.start_time.unwrap_or(NaiveTime::MIN)),
        )
    }

    /// Último día que ocupa (el de inicio si no hay fin o el fin es anterior).
    pub fn last_day(&self) -> Option<NaiveDate> {
        let s = self.start?;
        Some(self.end.filter(|e| *e >= s).unwrap_or(s))
    }

    /// Mueve el inicio a `day` conservando hora, duración en días y recordatorio.
    pub fn moved_to(&self, day: NaiveDate) -> Self {
        let mut v = self.clone();
        if let Some(s) = self.start {
            if let Some(e) = self.end {
                v.end = Some(day + (e - s));
            }
            v.start = Some(day);
        }
        v
    }
}

fn mins(t: NaiveTime) -> i64 {
    use chrono::Timelike;
    t.hour() as i64 * 60 + t.minute() as i64
}

fn from_mins(m: i64) -> NaiveTime {
    let m = m.clamp(0, 1439);
    NaiveTime::from_hms_opt((m / 60) as u32, (m % 60) as u32, 0).unwrap_or(NaiveTime::MIN)
}

impl DateVal {
    /// Intervalo del evento en `day`, en minutos desde las 00:00, y si tiene hora.
    /// Sin hora ocupa todo el día; con hora de inicio y sin fin dura 60 min.
    pub fn day_span(&self, day: NaiveDate) -> Option<(i64, i64, bool)> {
        let s = self.start?;
        let last = self.last_day()?;
        if day < s || day > last {
            return None;
        }
        let timed = self.start_time.is_some();
        let a = if day == s {
            self.start_time.map(mins).unwrap_or(0)
        } else {
            0
        };
        let b = if day == last {
            match self.end_time {
                Some(t) => mins(t),
                None if day == s && timed => (a + 60).min(1440),
                None => 1440,
            }
        } else {
            1440
        };
        Some((a, b.max(a + 1).min(1440), timed))
    }

    /// Fija inicio y fin (minutos) del evento en `day`; solo toca los extremos que caen ese día.
    pub fn set_day_span(&mut self, day: NaiveDate, start: i64, end: i64) {
        let (Some(s), Some(last)) = (self.start, self.last_day()) else {
            return;
        };
        let (start, end) = (start.clamp(0, 1439), end.clamp(1, 1440));
        let end = end.max(start + 1);
        if day == s {
            self.start_time = Some(from_mins(start));
        }
        if day == last {
            if self.end.is_none() {
                self.end = Some(day);
            }
            self.end_time = Some(from_mins(end));
        }
    }
}

/// Opciones de recordatorio, en minutos de antelación.
pub const REMINDERS: [u32; 7] = [0, 5, 10, 15, 30, 60, 1440];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for t in [
            "2026-12-07",
            "2026-12-07 09:30",
            "2026-12-07/2026-12-09",
            "2026-12-07 09:30/2026-12-07 11:00@15",
            "2026-12-07@0",
        ] {
            assert_eq!(DateVal::parse(t).to_text(), t, "{t}");
        }
        assert!(DateVal::parse("").is_empty());
        assert!(DateVal::parse("basura").is_empty());
    }

    #[test]
    fn legacy_prefix_still_readable() {
        let v = DateVal::parse("2026-12-07/2026-12-09");
        assert_eq!(&v.to_text()[..10], "2026-12-07");
        assert_eq!(v.last_day(), NaiveDate::from_ymd_opt(2026, 12, 9));
    }

    #[test]
    fn day_spans() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let mut v = DateVal::parse("2026-12-07 09:30");
        assert_eq!(v.day_span(d), Some((570, 630, true)));
        v.set_day_span(d, 600, 720);
        assert_eq!(v.to_text(), "2026-12-07 10:00/2026-12-07 12:00");
        assert_eq!(
            DateVal::parse("2026-12-07").day_span(d),
            Some((0, 1440, false))
        );
        assert_eq!(v.day_span(d.succ_opt().unwrap()), None);
    }

    #[test]
    fn move_keeps_span() {
        let v = DateVal::parse("2026-12-07 09:30/2026-12-09 10:00@5");
        let m = v.moved_to(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap());
        assert_eq!(m.to_text(), "2026-12-20 09:30/2026-12-22 10:00@5");
    }
}
