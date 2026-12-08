//! Motor de fórmulas compatible con las fórmulas de Notion (Formulas 2.0).
//!
//! Tipos: texto, número, booleano, fecha, rango de fechas y listas.
//! Operadores: `+ - * / % ^`, `== != < > <= >=`, `&& ||` (o `and or`), `!`/`not`, `c ? a : b`.
//! Se admite la forma con punto (`prop("Tags").length()`), listas literales `[1, 2]`,
//! variables con `let`/`lets` y `current`/`index` dentro de `map`, `filter`, `find`…
//!
//! Extensión propia: `notify(condición, mensaje, [fecha], [color_título], [color_detalle], [detalle])` lanza un aviso en la campana
//! cuando la condición se cumple (ver [`eval_notices`]).

use crate::i18n::tr;
use chrono::{
    DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Empty,
    Num(f64),
    Str(String),
    Bool(bool),
    /// Fecha; el booleano indica si lleva hora.
    Date(NaiveDateTime, bool),
    /// Rango de fechas (inicio, fin, con hora).
    Range(NaiveDateTime, NaiveDateTime, bool),
    List(Vec<Value>),
}

/// Aviso lanzado por `notify()`.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub message: String,
    pub date: Option<NaiveDate>,
    /// Color del título (nombre o #rrggbb), si la fórmula lo pide.
    pub title_color: Option<String>,
    /// Color del subtítulo (nombre o #rrggbb), si la fórmula lo pide.
    pub sub_color: Option<String>,
    /// Texto propio para la línea de detalle (en vez de la fecha).
    pub detail: Option<String>,
}

impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Value::Empty => false,
            Value::Num(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::Bool(b) => *b,
            Value::List(l) => !l.is_empty(),
            Value::Date(..) | Value::Range(..) => true,
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Str(s) => s.trim().parse().ok(),
            Value::Bool(b) => Some(*b as u8 as f64),
            Value::Date(d, _) => Some(millis(*d) as f64),
            _ => None,
        }
    }
    /// Texto para mostrar (números sin ceros sobrantes).
    pub fn text(&self) -> String {
        match self {
            Value::Empty => String::new(),
            Value::Num(n) => fmt_num(*n),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Date(d, t) => fmt_date(*d, *t),
            Value::Range(a, b, t) => format!("{} → {}", fmt_date(*a, *t), fmt_date(*b, *t)),
            Value::List(l) => l.iter().map(Value::text).collect::<Vec<_>>().join(", "),
        }
    }
    pub fn is_empty(&self) -> bool {
        match self {
            Value::Empty => true,
            Value::Str(s) => s.trim().is_empty(),
            Value::List(l) => l.is_empty(),
            _ => false,
        }
    }
}

/// `style()` marca el texto con `\u{2}args\u{1f}texto\u{3}`; así viaja dentro de los textos
/// (se puede concatenar) y la celda lo dibuja con color, negrita, etc.
pub fn strip_style(s: &str) -> String {
    if !s.contains('\u{2}') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        match c {
            '\u{2}' => skip = true,
            '\u{1f}' => skip = false,
            '\u{3}' => {}
            _ if !skip => out.push(c),
            _ => {}
        }
    }
    out
}

/// Trozos de un texto con estilos: (texto, estilos como "b", "red", "gray_background"…).
pub fn style_runs(s: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![];
    let mut cur = String::new();
    let mut args: Vec<String> = vec![];
    let mut in_args = false;
    let mut head = String::new();
    let mut styled = false;
    for c in s.chars() {
        match c {
            '\u{2}' => {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), vec![]));
                }
                in_args = true;
                head.clear();
            }
            '\u{1f}' if in_args => {
                in_args = false;
                styled = true;
                args = head
                    .split(',')
                    .filter(|a| !a.is_empty())
                    .map(String::from)
                    .collect();
            }
            '\u{3}' => {
                if !cur.is_empty() {
                    out.push((
                        std::mem::take(&mut cur),
                        if styled { args.clone() } else { vec![] },
                    ));
                }
                styled = false;
            }
            _ if in_args => head.push(c),
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push((cur, vec![]));
    }
    out
}

pub fn fmt_num(n: f64) -> String {
    if !n.is_finite() {
        return "—".into();
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    let s = format!("{n:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

// ---------------- léxico ----------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Op(&'static str),
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    const OPS: [&str; 24] = [
        "==", "!=", "<=", ">=", "&&", "||", "+", "-", "*", "/", "%", "(", ")", ",", "<", ">", "!",
        "?", ":", "=", "^", ".", "[", "]",
    ];
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit()
            || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit()))
        {
            let s = i;
            let mut dot = false;
            while i < c.len()
                && (c[i].is_ascii_digit()
                    || (c[i] == '.' && !dot && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                dot |= c[i] == '.';
                i += 1;
            }
            let t: String = c[s..i].iter().collect();
            out.push(Tok::Num(t.parse().map_err(|_| {
                crate::i18n::tr_args("formula.invalid_number", &[("t", t.to_string())])
            })?));
        } else if ch == '"' || ch == '\'' || ch == '“' || ch == '”' {
            let close = if ch == '“' { '”' } else { ch };
            i += 1;
            let mut s = String::new();
            while i < c.len() && c[i] != close && !(close == '"' && c[i] == '”') {
                if c[i] == '\\' && i + 1 < c.len() {
                    i += 1;
                    match c[i] {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        '\\' => s.push('\\'),
                        q if q == close || q == '"' || q == '\'' => s.push(q),
                        // Otras secuencias (\d, \w…) se conservan para las expresiones regulares.
                        o => {
                            s.push('\\');
                            s.push(o);
                        }
                    }
                } else {
                    s.push(c[i]);
                }
                i += 1;
            }
            if i >= c.len() {
                return Err(tr("formula.missing_closing_quote").into());
            }
            i += 1;
            out.push(Tok::Str(s));
        } else if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok::Ident(c[s..i].iter().collect()));
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            if let Some(op) = OPS.iter().find(|o| o.len() == 2 && **o == two) {
                out.push(Tok::Op(op));
                i += 2;
            } else if let Some(op) = OPS.iter().find(|o| o.len() == 1 && o.starts_with(ch)) {
                out.push(Tok::Op(op));
                i += 1;
            } else {
                return Err(crate::i18n::tr_args(
                    "formula.unexpected_character",
                    &[("ch", ch.to_string())],
                ));
            }
        }
    }
    Ok(out)
}

// ---------------- sintaxis ----------------

#[derive(Debug)]
enum Expr {
    Lit(Value),
    Var(String),
    List(Vec<Expr>),
    Call(String, Vec<Expr>),
    Unary(&'static str, Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek_op(&self, op: &str) -> bool {
        matches!(self.t.get(self.i), Some(Tok::Op(o)) if *o == op)
    }
    fn peek_word(&self, w: &str) -> bool {
        matches!(self.t.get(self.i), Some(Tok::Ident(o)) if o.eq_ignore_ascii_case(w))
    }
    fn eat(&mut self, op: &str) -> Result<(), String> {
        if self.peek_op(op) {
            self.i += 1;
            Ok(())
        } else {
            Err(crate::i18n::tr_args(
                "formula.expected",
                &[("op", op.to_string())],
            ))
        }
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let c = self.or()?;
        if self.peek_op("?") {
            self.i += 1;
            let a = self.expr()?;
            self.eat(":")?;
            let b = self.expr()?;
            return Ok(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn or(&mut self) -> Result<Expr, String> {
        let mut l = self.and()?;
        while self.peek_op("||") || self.peek_word("or") {
            self.i += 1;
            l = Expr::Bin("||", Box::new(l), Box::new(self.and()?));
        }
        Ok(l)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut l = self.eq()?;
        while self.peek_op("&&") || self.peek_word("and") {
            self.i += 1;
            l = Expr::Bin("&&", Box::new(l), Box::new(self.eq()?));
        }
        Ok(l)
    }
    fn eq(&mut self) -> Result<Expr, String> {
        let mut l = self.cmp()?;
        loop {
            let op = if self.peek_op("==") || self.peek_op("=") {
                "=="
            } else if self.peek_op("!=") {
                "!="
            } else {
                break;
            };
            self.i += 1;
            l = Expr::Bin(op, Box::new(l), Box::new(self.cmp()?));
        }
        Ok(l)
    }
    fn cmp(&mut self) -> Result<Expr, String> {
        let mut l = self.add()?;
        loop {
            let Some(op) = ["<=", ">=", "<", ">"].into_iter().find(|o| self.peek_op(o)) else {
                break;
            };
            self.i += 1;
            l = Expr::Bin(op, Box::new(l), Box::new(self.add()?));
        }
        Ok(l)
    }
    fn add(&mut self) -> Result<Expr, String> {
        let mut l = self.mul()?;
        loop {
            let Some(op) = ["+", "-"].into_iter().find(|o| self.peek_op(o)) else {
                break;
            };
            self.i += 1;
            l = Expr::Bin(op, Box::new(l), Box::new(self.mul()?));
        }
        Ok(l)
    }
    fn mul(&mut self) -> Result<Expr, String> {
        let mut l = self.pow()?;
        loop {
            let Some(op) = ["*", "/", "%"].into_iter().find(|o| self.peek_op(o)) else {
                break;
            };
            self.i += 1;
            l = Expr::Bin(op, Box::new(l), Box::new(self.pow()?));
        }
        Ok(l)
    }
    fn pow(&mut self) -> Result<Expr, String> {
        let mut l = self.unary()?;
        while self.peek_op("^") {
            self.i += 1;
            l = Expr::Bin("^", Box::new(l), Box::new(self.unary()?));
        }
        Ok(l)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.peek_op("-") {
            self.i += 1;
            return Ok(Expr::Unary("-", Box::new(self.unary()?)));
        }
        if self.peek_op("!") || self.peek_word("not") {
            self.i += 1;
            return Ok(Expr::Unary("!", Box::new(self.unary()?)));
        }
        self.postfix()
    }
    /// `x.f(a, b)` equivale a `f(x, a, b)`.
    fn postfix(&mut self) -> Result<Expr, String> {
        let mut e = self.primary()?;
        while self.peek_op(".") {
            self.i += 1;
            let Some(Tok::Ident(name)) = self.t.get(self.i).cloned() else {
                return Err(tr("formula.a_function_name_must_follow").into());
            };
            self.i += 1;
            let mut args = vec![e];
            if self.peek_op("(") {
                args.extend(self.args()?);
            }
            e = Expr::Call(name.to_lowercase(), args);
        }
        Ok(e)
    }
    fn args(&mut self) -> Result<Vec<Expr>, String> {
        self.eat("(")?;
        let mut args = vec![];
        if !self.peek_op(")") {
            loop {
                args.push(self.expr()?);
                if self.peek_op(",") {
                    self.i += 1;
                } else {
                    break;
                }
            }
        }
        self.eat(")")?;
        Ok(args)
    }
    fn primary(&mut self) -> Result<Expr, String> {
        let tok = self
            .t
            .get(self.i)
            .cloned()
            .ok_or(tr("formula.the_formula_is_incomplete"))?;
        self.i += 1;
        match tok {
            Tok::Num(n) => Ok(Expr::Lit(Value::Num(n))),
            Tok::Str(s) => Ok(Expr::Lit(Value::Str(s))),
            Tok::Op("(") => {
                let e = self.expr()?;
                self.eat(")")?;
                Ok(e)
            }
            Tok::Op("[") => {
                let mut items = vec![];
                if !self.peek_op("]") {
                    loop {
                        items.push(self.expr()?);
                        if self.peek_op(",") {
                            self.i += 1;
                        } else {
                            break;
                        }
                    }
                }
                self.eat("]")?;
                Ok(Expr::List(items))
            }
            Tok::Ident(name) => {
                let lower = name.to_lowercase();
                match lower.as_str() {
                    "true" => return Ok(Expr::Lit(Value::Bool(true))),
                    "false" => return Ok(Expr::Lit(Value::Bool(false))),
                    _ => {}
                }
                if self.peek_op("(") {
                    let args = self.args()?;
                    Ok(Expr::Call(lower, args))
                } else {
                    // Variable (let, current, index) o función sin argumentos (pi, e…).
                    Ok(Expr::Var(name))
                }
            }
            Tok::Op(o) => Err(crate::i18n::tr_args(
                "formula.unexpected",
                &[("o", o.to_string())],
            )),
        }
    }
}

// ---------------- fechas ----------------

fn millis(d: NaiveDateTime) -> i64 {
    Local
        .from_local_datetime(&d)
        .earliest()
        .map(|x| x.timestamp_millis())
        .unwrap_or_else(|| d.and_utc().timestamp_millis())
}

/// Convierte un valor en fecha (y si lleva hora).
fn to_date(v: &Value) -> Option<(NaiveDateTime, bool)> {
    match v {
        Value::Date(d, t) => Some((*d, *t)),
        Value::Range(a, _, t) => Some((*a, *t)),
        Value::Str(s) => parse_date(s),
        _ => None,
    }
}

fn parse_date(s: &str) -> Option<(NaiveDateTime, bool)> {
    let s = s.trim();
    for f in [
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M:%S%.f",
    ] {
        if let Ok(d) = NaiveDateTime::parse_from_str(s, f) {
            return Some((d, true));
        }
    }
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some((d.with_timezone(&Local).naive_local(), true));
    }
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|d| (d, false))
}

/// Valor de fecha a partir del texto guardado en una celda ("2026-03-10" o con hora).
pub fn parse_date_value(s: &str) -> Value {
    match parse_date(s) {
        Some((d, t)) => Value::Date(d, t),
        None => Value::Str(s.to_string()),
    }
}

fn fmt_date(d: NaiveDateTime, time: bool) -> String {
    if time {
        d.format("%Y-%m-%d %H:%M").to_string()
    } else {
        d.format("%Y-%m-%d").to_string()
    }
}

fn add_months(d: NaiveDateTime, m: i64) -> NaiveDateTime {
    let total = d.year() as i64 * 12 + d.month0() as i64 + m;
    let (y, mo) = (total.div_euclid(12) as i32, total.rem_euclid(12) as u32 + 1);
    let mut day = d.day();
    loop {
        if let Some(nd) = NaiveDate::from_ymd_opt(y, mo, day) {
            return nd.and_time(d.time());
        }
        day -= 1;
    }
}

/// Meses completos de `b` a `a` (con signo).
fn months_between(a: NaiveDateTime, b: NaiveDateTime) -> i64 {
    let mut m = (a.year() as i64 - b.year() as i64) * 12 + a.month() as i64 - b.month() as i64;
    if m > 0 && a < add_months(b, m) {
        m -= 1;
    } else if m < 0 && a > add_months(b, m) {
        m += 1;
    }
    m
}

fn month_name(i: usize) -> &'static str {
    const K: [&str; 12] = [
        "cal.month.0",
        "cal.month.1",
        "cal.month.2",
        "cal.month.3",
        "cal.month.4",
        "cal.month.5",
        "cal.month.6",
        "cal.month.7",
        "cal.month.8",
        "cal.month.9",
        "cal.month.10",
        "cal.month.11",
    ];
    crate::i18n::tr(K[i % 12])
}

fn day_name(i: usize) -> &'static str {
    const K: [&str; 7] = [
        "cal.day.0",
        "cal.day.1",
        "cal.day.2",
        "cal.day.3",
        "cal.day.4",
        "cal.day.5",
        "cal.day.6",
    ];
    crate::i18n::tr(K[i % 7])
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// Formato de fecha con las marcas habituales (`YYYY MM DD HH mm`, `MMMM`, `dddd`, `A`…).
/// Lo que va entre corchetes se copia tal cual.
fn format_date(d: NaiveDateTime, f: &str) -> String {
    const TOKENS: [&str; 20] = [
        "YYYY", "MMMM", "dddd", "MMM", "ddd", "YY", "MM", "DD", "HH", "hh", "mm", "ss", "Y", "M",
        "D", "H", "h", "m", "s", "A",
    ];
    let c: Vec<char> = f.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '['
            && let Some(end) = c[i..].iter().position(|x| *x == ']')
        {
            out.extend(&c[i + 1..i + end]);
            i += end + 1;
            continue;
        }
        let rest: String = c[i..].iter().collect();
        if rest.starts_with("a") && !rest.starts_with("ab") && rest.len() == rest.chars().count() {
            // "a" suelto: am/pm en minúsculas.
            if rest.chars().nth(1).is_none_or(|x| !x.is_alphabetic()) {
                out.push_str(if d.hour() < 12 { "am" } else { "pm" });
                i += 1;
                continue;
            }
        }
        let Some(t) = TOKENS.iter().find(|t| rest.starts_with(**t)) else {
            out.push(c[i]);
            i += 1;
            continue;
        };
        let h12 = if d.hour().is_multiple_of(12) {
            12
        } else {
            d.hour() % 12
        };
        match *t {
            "YYYY" | "Y" => out.push_str(&d.year().to_string()),
            "YY" => out.push_str(&format!("{:02}", d.year().rem_euclid(100))),
            "MMMM" => out.push_str(&cap(month_name(d.month0() as usize))),
            "MMM" => out.push_str(&cap(&month_name(d.month0() as usize)
                .chars()
                .take(3)
                .collect::<String>())),
            "MM" => out.push_str(&format!("{:02}", d.month())),
            "M" => out.push_str(&d.month().to_string()),
            "dddd" => out.push_str(&cap(day_name(d.weekday().num_days_from_monday() as usize))),
            "ddd" => out.push_str(&cap(&day_name(d.weekday().num_days_from_monday() as usize)
                .chars()
                .take(3)
                .collect::<String>())),
            "DD" => out.push_str(&format!("{:02}", d.day())),
            "D" => out.push_str(&d.day().to_string()),
            "HH" => out.push_str(&format!("{:02}", d.hour())),
            "H" => out.push_str(&d.hour().to_string()),
            "hh" => out.push_str(&format!("{h12:02}")),
            "h" => out.push_str(&h12.to_string()),
            "mm" => out.push_str(&format!("{:02}", d.minute())),
            "m" => out.push_str(&d.minute().to_string()),
            "ss" => out.push_str(&format!("{:02}", d.second())),
            "s" => out.push_str(&d.second().to_string()),
            _ => out.push_str(if d.hour() < 12 { "AM" } else { "PM" }),
        }
        i += t.len();
    }
    out
}

// ---------------- evaluación ----------------

fn cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    if (matches!(a, Value::Date(..)) || matches!(b, Value::Date(..)))
        && let (Some((x, _)), Some((y, _))) = (to_date(a), to_date(b))
    {
        return x.cmp(&y);
    }
    match (a.num(), b.num()) {
        (Some(x), Some(y)) if !matches!(a, Value::Str(_)) || !matches!(b, Value::Str(_)) => {
            x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
        }
        _ => a.text().cmp(&b.text()),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    if let (Value::List(x), Value::List(y)) = (a, b) {
        return x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q));
    }
    cmp(a, b).is_eq() && a.is_empty() == b.is_empty()
}

fn num_arg(v: &Value, f: &str) -> Result<f64, String> {
    v.num()
        .ok_or_else(|| crate::i18n::tr_args("formula.needs_a_number", &[("f", f.to_string())]))
}

/// Números de los argumentos, aplanando las listas.
fn nums_of(v: &[Value], out: &mut Vec<f64>) {
    for x in v {
        match x {
            Value::List(l) => nums_of(l, out),
            other => out.extend(other.num()),
        }
    }
}

fn group_thousands(n: f64, decimals: Option<usize>) -> String {
    let s = match decimals {
        Some(d) => format!("{:.*}", d, n.abs()),
        None => fmt_num(n.abs()),
    };
    let (int, frac) = s
        .split_once('.')
        .map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
    let mut g = String::new();
    for (k, ch) in int.chars().enumerate() {
        if k > 0 && (int.len() - k) % 3 == 0 {
            g.push(',');
        }
        g.push(ch);
    }
    if let Some(f) = frac {
        g.push('.');
        g.push_str(f);
    }
    if n < 0.0 { format!("-{g}") } else { g }
}

fn format_number(n: f64, fmt: &str, decimals: Option<usize>) -> String {
    let sym = match fmt {
        "usd" | "dollar" | "mxn" | "cad" | "aud" | "clp" | "cop" | "ars" => "$",
        "eur" | "euro" => "€",
        "gbp" | "pound" => "£",
        "jpy" | "yen" | "cny" | "rmb" => "¥",
        "inr" | "rupee" => "₹",
        "krw" | "won" => "₩",
        "brl" => "R$",
        _ => "",
    };
    match fmt {
        "percent" | "%" => format!("{}%", group_thousands(n * 100.0, decimals)),
        _ if !sym.is_empty() => {
            let d = decimals.unwrap_or(if n.fract() == 0.0 { 0 } else { 2 });
            let body = group_thousands(n.abs(), Some(d));
            if n < 0.0 {
                format!("-{sym}{body}")
            } else {
                format!("{sym}{body}")
            }
        }
        _ => group_thousands(n, decimals),
    }
}

fn regex(p: &str) -> Result<regex::Regex, String> {
    regex::Regex::new(p).map_err(|_| {
        crate::i18n::tr_args(
            "formula.invalid_regular_expression",
            &[("p", p.to_string())],
        )
    })
}

fn norm_idx(i: f64, len: usize) -> usize {
    if i < 0.0 {
        (len as f64 + i).max(0.0) as usize
    } else {
        (i as usize).min(len)
    }
}

struct Ctx<'a> {
    prop: &'a dyn Fn(&str) -> Value,
    vars: Vec<(String, Value)>,
    notices: Vec<Notice>,
}

impl Ctx<'_> {
    fn with<T>(&mut self, vars: Vec<(String, Value)>, f: impl FnOnce(&mut Self) -> T) -> T {
        let n = self.vars.len();
        self.vars.extend(vars);
        let r = f(self);
        self.vars.truncate(n);
        r
    }
}

fn eval_expr(e: &Expr, cx: &mut Ctx) -> Result<Value, String> {
    use Value::*;
    Ok(match e {
        Expr::Lit(v) => v.clone(),
        Expr::Var(name) => {
            if let Some((_, v)) = cx.vars.iter().rev().find(|(n, _)| n == name) {
                return Ok(v.clone());
            }
            match name.to_lowercase().as_str() {
                "pi" => Num(std::f64::consts::PI),
                "e" => Num(std::f64::consts::E),
                _ => {
                    return Err(crate::i18n::tr_args(
                        "formula.is_not_a_function_or",
                        &[("name", name.to_string())],
                    ));
                }
            }
        }
        Expr::List(items) => List(
            items
                .iter()
                .map(|x| eval_expr(x, cx))
                .collect::<Result<_, _>>()?,
        ),
        Expr::Cond(c, a, b) => {
            if eval_expr(c, cx)?.truthy() {
                eval_expr(a, cx)?
            } else {
                eval_expr(b, cx)?
            }
        }
        Expr::Unary(op, x) => {
            let v = eval_expr(x, cx)?;
            match *op {
                "-" => Num(-num_arg(&v, "-")?),
                _ => Bool(!v.truthy()),
            }
        }
        Expr::Bin(op, l, r) => {
            let a = eval_expr(l, cx)?;
            if *op == "&&" && !a.truthy() {
                return Ok(Bool(false));
            }
            if *op == "||" && a.truthy() {
                return Ok(Bool(true));
            }
            let b = eval_expr(r, cx)?;
            match *op {
                "&&" | "||" => Bool(b.truthy()),
                "+" => match (&a, &b) {
                    (Num(x), Num(y)) => Num(x + y),
                    (Num(x), Empty) | (Empty, Num(x)) => Num(*x),
                    (List(x), List(y)) => List(x.iter().chain(y).cloned().collect()),
                    _ => Str(a.text() + &b.text()),
                },
                "-" | "*" | "/" | "%" | "^" => {
                    let x = a.num().unwrap_or(0.0);
                    let y = b.num().unwrap_or(0.0);
                    match *op {
                        "-" => Num(x - y),
                        "*" => Num(x * y),
                        "/" => {
                            if y == 0.0 {
                                return Err(tr("formula.division_by_zero").into());
                            }
                            Num(x / y)
                        }
                        "%" => Num(x % y),
                        _ => Num(x.powf(y)),
                    }
                }
                "==" => Bool(same(&a, &b)),
                "!=" => Bool(!same(&a, &b)),
                "<" => Bool(cmp(&a, &b).is_lt()),
                ">" => Bool(cmp(&a, &b).is_gt()),
                "<=" => Bool(cmp(&a, &b).is_le()),
                _ => Bool(cmp(&a, &b).is_ge()),
            }
        }
        Expr::Call(name, args) => call(name, args, cx)?,
    })
}

/// Funciones que evalúan sus argumentos a su manera (condicionales, variables, lambdas).
fn call(name: &str, args: &[Expr], cx: &mut Ctx) -> Result<Value, String> {
    use Value::*;
    match name {
        "if" => {
            if args.len() != 3 {
                return Err(tr("formula.if_needs_3_arguments_if").into());
            }
            return if eval_expr(&args[0], cx)?.truthy() {
                eval_expr(&args[1], cx)
            } else {
                eval_expr(&args[2], cx)
            };
        }
        "ifs" => {
            let mut k = 0;
            while k + 1 < args.len() {
                if eval_expr(&args[k], cx)?.truthy() {
                    return eval_expr(&args[k + 1], cx);
                }
                k += 2;
            }
            return if k < args.len() {
                eval_expr(&args[k], cx)
            } else {
                Ok(Empty)
            };
        }
        "let" | "lets" => {
            if args.len() < 3 || args.len().is_multiple_of(2) {
                return Err(crate::i18n::tr_args(
                    "formula.is_used_like_this_name",
                    &[("name", name.to_string())],
                ));
            }
            let n = cx.vars.len();
            for pair in args[..args.len() - 1].chunks(2) {
                let Expr::Var(var) = &pair[0] else {
                    cx.vars.truncate(n);
                    return Err(crate::i18n::tr_args(
                        "formula.the_variable_name_goes_without",
                        &[("name", name.to_string())],
                    ));
                };
                let val = eval_expr(&pair[1], cx).inspect_err(|_| cx.vars.truncate(n))?;
                cx.vars.push((var.clone(), val));
            }
            let r = eval_expr(&args[args.len() - 1], cx);
            cx.vars.truncate(n);
            return r;
        }
        "map" | "filter" | "find" | "findindex" | "some" | "every" => {
            if args.len() != 2 {
                return Err(crate::i18n::tr_args(
                    "formula.needs_a_list_and_an",
                    &[("name", name.to_string())],
                ));
            }
            let list = match eval_expr(&args[0], cx)? {
                List(l) => l,
                Empty => vec![],
                other => vec![other],
            };
            let mut out = vec![];
            for (i, item) in list.iter().enumerate() {
                let v = cx.with(
                    vec![
                        ("current".into(), item.clone()),
                        ("index".into(), Num(i as f64)),
                    ],
                    |cx| eval_expr(&args[1], cx),
                )?;
                match name {
                    "map" => out.push(v),
                    "filter" if v.truthy() => out.push(item.clone()),
                    "find" if v.truthy() => return Ok(item.clone()),
                    "findindex" if v.truthy() => return Ok(Num(i as f64)),
                    "some" if v.truthy() => return Ok(Bool(true)),
                    "every" if !v.truthy() => return Ok(Bool(false)),
                    _ => {}
                }
            }
            return Ok(match name {
                "map" | "filter" => List(out),
                "find" => Empty,
                "findindex" => Num(-1.0),
                "some" => Bool(false),
                _ => Bool(true),
            });
        }
        _ => {}
    }
    let v: Vec<Value> = args
        .iter()
        .map(|a| eval_expr(a, cx))
        .collect::<Result<_, _>>()?;
    call_eager(name, &v, cx)
}

fn call_eager(name: &str, v: &[Value], cx: &mut Ctx) -> Result<Value, String> {
    use Value::*;
    let arg = |k: usize| v.get(k).cloned().unwrap_or(Empty);
    let need = |n: usize| {
        if v.len() < n {
            Err(crate::i18n::tr_n_args(
                "formula.needs_arguments",
                n,
                &[("name", name.to_string())],
            ))
        } else {
            Ok(())
        }
    };
    let list = |k: usize| -> Vec<Value> {
        match v.get(k) {
            Some(List(l)) => l.clone(),
            Some(Empty) | None => vec![],
            Some(o) => vec![o.clone()],
        }
    };
    Ok(match name {
        "prop" => {
            need(1)?;
            (cx.prop)(&arg(0).text())
        }
        "id" => {
            if v.is_empty() {
                (cx.prop)("\u{1}id")
            } else {
                Str(arg(0).text())
            }
        }
        "notify" | "avisar" | "notificar" => {
            need(2)?;
            if !arg(0).truthy() {
                return Ok(Empty);
            }
            let message = arg(1).text();
            let date = v.get(2).and_then(to_date).map(|(d, _)| d.date());
            let color = |i: usize| {
                v.get(i)
                    .map(|x| x.text().trim().to_lowercase())
                    .filter(|s| !s.is_empty())
            };
            cx.notices.push(Notice {
                message: message.clone(),
                date,
                title_color: color(3),
                sub_color: color(4),
                detail: v
                    .get(5)
                    .map(|x| x.text().trim().to_string())
                    .filter(|s| !s.is_empty()),
            });
            Str(message)
        }
        // ---- texto y listas ----
        "concat" => {
            if matches!(v.first(), Some(List(_))) {
                List(
                    v.iter()
                        .flat_map(|x| match x {
                            List(l) => l.clone(),
                            Empty => vec![],
                            o => vec![o.clone()],
                        })
                        .collect(),
                )
            } else {
                Str(v.iter().map(Value::text).collect())
            }
        }
        "join" => {
            need(1)?;
            if let List(l) = &v[0] {
                Str(l
                    .iter()
                    .map(Value::text)
                    .collect::<Vec<_>>()
                    .join(&arg(1).text()))
            } else {
                // Forma antigua: join(separador, a, b, …).
                Str(v[1..]
                    .iter()
                    .map(Value::text)
                    .collect::<Vec<_>>()
                    .join(&arg(0).text()))
            }
        }
        "split" => {
            need(1)?;
            let s = arg(0).text();
            let sep = arg(1).text();
            if s.is_empty() {
                List(vec![])
            } else if sep.is_empty() {
                List(s.chars().map(|c| Str(c.to_string())).collect())
            } else {
                List(s.split(&sep).map(|p| Str(p.to_string())).collect())
            }
        }
        "length" => match arg(0) {
            List(l) => Num(l.len() as f64),
            o => Num(o.text().chars().count() as f64),
        },
        "upper" => Str(arg(0).text().to_uppercase()),
        "lower" => Str(arg(0).text().to_lowercase()),
        "trim" => Str(arg(0).text().trim().to_string()),
        "repeat" => {
            need(2)?;
            Str(arg(0)
                .text()
                .repeat(num_arg(&arg(1), name)?.max(0.0) as usize))
        }
        "padstart" | "padend" => {
            need(2)?;
            let s = arg(0).text();
            let n = num_arg(&arg(1), name)?.max(0.0) as usize;
            let pad = if v.len() > 2 {
                arg(2).text()
            } else {
                " ".into()
            };
            let len = s.chars().count();
            if pad.is_empty() || len >= n {
                Str(s)
            } else {
                let fill: String = pad.chars().cycle().take(n - len).collect();
                Str(if name == "padstart" {
                    fill + &s
                } else {
                    s + &fill
                })
            }
        }
        "startswith" | "endswith" => {
            need(2)?;
            let (s, t) = (arg(0).text(), arg(1).text());
            Bool(if name == "startswith" {
                s.starts_with(&t)
            } else {
                s.ends_with(&t)
            })
        }
        "contains" | "includes" => {
            need(2)?;
            if let List(l) = &v[0] {
                Bool(l.iter().any(|x| same(x, &v[1])))
            } else {
                Bool(
                    arg(0)
                        .text()
                        .to_lowercase()
                        .contains(&arg(1).text().to_lowercase()),
                )
            }
        }
        "test" => {
            need(2)?;
            Bool(regex(&arg(1).text())?.is_match(&arg(0).text()))
        }
        "match" => {
            need(2)?;
            let t = arg(0).text();
            List(
                regex(&arg(1).text())?
                    .find_iter(&t)
                    .map(|m| Str(m.as_str().to_string()))
                    .collect(),
            )
        }
        "replace" | "replaceall" => {
            need(3)?;
            let (s, to) = (arg(0).text(), arg(2).text());
            let re = regex(&arg(1).text())?;
            // En Notion `$1` no se interpreta: se escribe tal cual.
            let to = to.replace('$', "$$");
            Str(if name == "replace" {
                re.replacen(&s, 1, to.as_str()).into_owned()
            } else {
                re.replace_all(&s, to.as_str()).into_owned()
            })
        }
        "substring" => {
            need(2)?;
            let s: Vec<char> = arg(0).text().chars().collect();
            let a = norm_idx(num_arg(&arg(1), name)?, s.len());
            let b = v
                .get(2)
                .and_then(Value::num)
                .map(|n| norm_idx(n, s.len()))
                .unwrap_or(s.len())
                .max(a);
            Str(s[a..b].iter().collect())
        }
        "slice" => {
            need(2)?;
            let a_n = num_arg(&arg(1), name)?;
            let b_n = v.get(2).and_then(Value::num);
            if let List(l) = &v[0] {
                let a = norm_idx(a_n, l.len());
                let b = b_n.map(|n| norm_idx(n, l.len())).unwrap_or(l.len()).max(a);
                List(l[a..b].to_vec())
            } else {
                let s: Vec<char> = arg(0).text().chars().collect();
                let a = norm_idx(a_n, s.len());
                let b = b_n.map(|n| norm_idx(n, s.len())).unwrap_or(s.len()).max(a);
                Str(s[a..b].iter().collect())
            }
        }
        "at" => {
            need(2)?;
            let i = num_arg(&arg(1), name)?;
            if let List(l) = &v[0] {
                let k = if i < 0.0 { l.len() as f64 + i } else { i };
                if k < 0.0 {
                    Empty
                } else {
                    l.get(k as usize).cloned().unwrap_or(Empty)
                }
            } else {
                let s: Vec<char> = arg(0).text().chars().collect();
                let k = if i < 0.0 { s.len() as f64 + i } else { i };
                if k < 0.0 {
                    Empty
                } else {
                    s.get(k as usize)
                        .map(|c| Str(c.to_string()))
                        .unwrap_or(Empty)
                }
            }
        }
        "first" => list(0).first().cloned().unwrap_or(Empty),
        "last" => list(0).last().cloned().unwrap_or(Empty),
        "reverse" => List(list(0).into_iter().rev().collect()),
        "sort" => {
            let mut l = list(0);
            l.sort_by(cmp);
            List(l)
        }
        "unique" => {
            let mut out: Vec<Value> = vec![];
            for x in list(0) {
                if !out.iter().any(|y| same(&x, y)) {
                    out.push(x);
                }
            }
            List(out)
        }
        "flat" => List(
            list(0)
                .into_iter()
                .flat_map(|x| match x {
                    List(l) => l,
                    o => vec![o],
                })
                .collect(),
        ),
        "format" | "string" | "tostring" => Str(arg(0).text()),
        "link" => {
            need(2)?;
            Str(format!("[{}]({})", arg(0).text(), arg(1).text()))
        }
        "style" => {
            need(1)?;
            let args: Vec<String> = v[1..].iter().map(|a| a.text().to_lowercase()).collect();
            Str(format!(
                "\u{2}{}\u{1f}{}\u{3}",
                args.join(","),
                strip_style(&arg(0).text())
            ))
        }
        "unstyle" => Str(strip_style(&arg(0).text())),
        "name" | "email" => Str(arg(0).text()),
        // ---- números ----
        "add" => Num(num_arg(&arg(0), name)? + num_arg(&arg(1), name)?),
        "subtract" => Num(num_arg(&arg(0), name)? - num_arg(&arg(1), name)?),
        "multiply" => Num(num_arg(&arg(0), name)? * num_arg(&arg(1), name)?),
        "divide" => {
            let d = num_arg(&arg(1), name)?;
            if d == 0.0 {
                return Err(tr("formula.division_by_zero").into());
            }
            Num(num_arg(&arg(0), name)? / d)
        }
        "mod" => Num(num_arg(&arg(0), name)? % num_arg(&arg(1), name)?),
        "pow" => Num(num_arg(&arg(0), name)?.powf(num_arg(&arg(1), name)?)),
        "equal" => Bool(same(&arg(0), &arg(1))),
        "unequal" => Bool(!same(&arg(0), &arg(1))),
        "larger" => Bool(cmp(&arg(0), &arg(1)).is_gt()),
        "largereq" => Bool(cmp(&arg(0), &arg(1)).is_ge()),
        "smaller" => Bool(cmp(&arg(0), &arg(1)).is_lt()),
        "smallereq" => Bool(cmp(&arg(0), &arg(1)).is_le()),
        "round" => {
            let x = num_arg(&arg(0), name)?;
            let d = v.get(1).and_then(Value::num).unwrap_or(0.0);
            let f = 10f64.powi(d as i32);
            Num((x * f).round() / f)
        }
        "floor" => Num(num_arg(&arg(0), name)?.floor()),
        "ceil" => Num(num_arg(&arg(0), name)?.ceil()),
        "abs" => Num(num_arg(&arg(0), name)?.abs()),
        "sqrt" => Num(num_arg(&arg(0), name)?.sqrt()),
        "cbrt" => Num(num_arg(&arg(0), name)?.cbrt()),
        "exp" => Num(num_arg(&arg(0), name)?.exp()),
        "ln" => Num(num_arg(&arg(0), name)?.ln()),
        "log10" | "log" => Num(num_arg(&arg(0), name)?.log10()),
        "log2" => Num(num_arg(&arg(0), name)?.log2()),
        "sign" => {
            let x = num_arg(&arg(0), name)?;
            Num(if x == 0.0 { 0.0 } else { x.signum() })
        }
        "pi" => Num(std::f64::consts::PI),
        "e" => Num(std::f64::consts::E),
        "min" | "max" | "sum" | "mean" | "average" | "avg" | "median" => {
            let mut nums = vec![];
            nums_of(v, &mut nums);
            if nums.is_empty() {
                Empty
            } else {
                nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let n = nums.len();
                Num(match name {
                    "min" => nums[0],
                    "max" => nums[n - 1],
                    "sum" => nums.iter().sum(),
                    "median" => {
                        if n % 2 == 1 {
                            nums[n / 2]
                        } else {
                            (nums[n / 2 - 1] + nums[n / 2]) / 2.0
                        }
                    }
                    _ => nums.iter().sum::<f64>() / n as f64,
                })
            }
        }
        "tonumber" => match arg(0) {
            // Texto con símbolos: se queda con los dígitos ("$1,200.50" → 1200.5).
            Str(s) => {
                let clean: String = s
                    .chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
                    .collect();
                clean.parse().map(Num).unwrap_or(Empty)
            }
            o => o.num().map(Num).unwrap_or(Empty),
        },
        "formatnumber" => {
            need(1)?;
            let fmt = if v.len() > 1 {
                arg(1).text().to_lowercase()
            } else {
                "number".into()
            };
            let dec = v.get(2).and_then(Value::num).map(|d| d.max(0.0) as usize);
            Str(format_number(num_arg(&arg(0), name)?, &fmt, dec))
        }
        // ---- lógica ----
        "empty" => Bool(match arg(0) {
            Num(n) => n == 0.0,
            o => o.is_empty(),
        }),
        "not" => Bool(!arg(0).truthy()),
        "and" => Bool(v.iter().all(Value::truthy)),
        "or" => Bool(v.iter().any(Value::truthy)),
        // ---- fechas ----
        "now" => Date(Local::now().naive_local(), true),
        "today" => Date(Local::now().date_naive().and_time(NaiveTime::MIN), false),
        "parsedate" => match to_date(&arg(0)) {
            Some((d, t)) => Date(d, t),
            None => Empty,
        },
        "timestamp" => match to_date(&arg(0)) {
            Some((d, _)) => Num(millis(d) as f64),
            None => Empty,
        },
        "fromtimestamp" => {
            let ms = num_arg(&arg(0), name)? as i64;
            match Local.timestamp_millis_opt(ms).single() {
                Some(d) => Date(
                    d.naive_local().with_second(0).unwrap_or(d.naive_local()),
                    true,
                ),
                None => Empty,
            }
        }
        "year" | "month" | "date" | "day" | "weekday" | "week" | "hour" | "minute" => {
            let Some((d, _)) = to_date(&arg(0)) else {
                return Ok(Empty);
            };
            Num(match name {
                "year" => d.year() as f64,
                "month" => d.month() as f64,
                "date" => d.day() as f64,
                "day" | "weekday" => d.weekday().number_from_monday() as f64,
                "week" => d.iso_week().week() as f64,
                "hour" => d.hour() as f64,
                _ => d.minute() as f64,
            })
        }
        "daterange" => {
            need(2)?;
            match (to_date(&arg(0)), to_date(&arg(1))) {
                (Some((a, t1)), Some((b, t2))) => Range(a, b, t1 || t2),
                _ => Empty,
            }
        }
        "datestart" | "dateend" => match arg(0) {
            Range(a, b, t) => Date(if name == "datestart" { a } else { b }, t),
            o => match to_date(&o) {
                Some((d, t)) => Date(d, t),
                None => Empty,
            },
        },
        "datebetween" => {
            need(3)?;
            let (Some((a, _)), Some((b, _))) = (to_date(&arg(0)), to_date(&arg(1))) else {
                return Ok(Empty);
            };
            let d = a - b;
            Num(match arg(2).text().to_lowercase().as_str() {
                "minutes" | "minute" | "minutos" => d.num_minutes() as f64,
                "hours" | "hour" | "horas" => d.num_hours() as f64,
                "weeks" | "week" | "semanas" => (d.num_days() / 7) as f64,
                "months" | "month" | "meses" => months_between(a, b) as f64,
                "quarters" | "quarter" | "trimestres" => (months_between(a, b) / 3) as f64,
                "years" | "year" | "años" => (months_between(a, b) / 12) as f64,
                _ => d.num_days() as f64,
            })
        }
        "dateadd" | "datesubtract" => {
            need(3)?;
            let Some((d, t)) = to_date(&arg(0)) else {
                return Ok(Empty);
            };
            let mut n = num_arg(&arg(1), name)? as i64;
            if name == "datesubtract" {
                n = -n;
            }
            let unit = arg(2).text().to_lowercase();
            let (r, t) = match unit.as_str() {
                "minutes" | "minute" | "minutos" => (d + Duration::minutes(n), true),
                "hours" | "hour" | "horas" => (d + Duration::hours(n), true),
                "weeks" | "week" | "semanas" => (d + Duration::weeks(n), t),
                "months" | "month" | "meses" => (add_months(d, n), t),
                "quarters" | "quarter" | "trimestres" => (add_months(d, n * 3), t),
                "years" | "year" | "años" => (add_months(d, n * 12), t),
                _ => (d + Duration::days(n), t),
            };
            Date(r, t)
        }
        "formatdate" => {
            need(2)?;
            let Some((d, _)) = to_date(&arg(0)) else {
                return Ok(Empty);
            };
            Str(format_date(d, &arg(1).text()))
        }
        _ => {
            return Err(crate::i18n::tr_args(
                "formula.unknown_function",
                &[("name", name.to_string())],
            ));
        }
    })
}

fn run(src: &str, prop: &dyn Fn(&str) -> Value) -> Result<(Value, Vec<Notice>), String> {
    if src.trim().is_empty() {
        return Ok((Value::Empty, vec![]));
    }
    let mut p = Parser { t: lex(src)?, i: 0 };
    let e = p.expr()?;
    if p.i < p.t.len() {
        return Err(tr("formula.unexpected_text_at_the_end").into());
    }
    let mut cx = Ctx {
        prop,
        vars: vec![],
        notices: vec![],
    };
    let v = eval_expr(&e, &mut cx)?;
    Ok((v, cx.notices))
}

/// Evalúa una fórmula. `prop` devuelve el valor de una propiedad por su nombre.
pub fn eval(src: &str, prop: &dyn Fn(&str) -> Value) -> Result<Value, String> {
    run(src, prop).map(|r| r.0)
}

/// Como [`eval`], pero devuelve también los avisos lanzados con `notify()`.
pub fn eval_notices(
    src: &str,
    prop: &dyn Fn(&str) -> Value,
) -> Result<(Value, Vec<Notice>), String> {
    run(src, prop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Value {
        let props = |name: &str| match name {
            "Precio" => Value::Num(10.0),
            "Nombre" => Value::Str("Ana".into()),
            "Hecho" => Value::Bool(true),
            "Inicio" => Value::Str("2026-01-31".into()),
            "Tags" => Value::List(vec![Value::Str("a".into()), Value::Str("b".into())]),
            _ => Value::Empty,
        };
        eval(src, &props).unwrap_or_else(|e| panic!("{src}: {e}"))
    }
    fn n(x: f64) -> Value {
        Value::Num(x)
    }
    fn s(x: &str) -> Value {
        Value::Str(x.into())
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(run("1 + 2 * 3"), n(7.0));
        assert_eq!(run("(1 + 2) * 3"), n(9.0));
        assert_eq!(run("prop(\"Precio\") * 1.5 - 1"), n(14.0));
        assert_eq!(run("-2 ^ 2"), n(4.0));
        assert_eq!(run("round(10 / 3, 2)"), n(3.33));
        assert_eq!(run("round(1234, -2)"), n(1200.0));
        assert_eq!(run("round(-0.6)"), n(-1.0));
        assert_eq!(run("let(radius, 4, round(pi() * radius ^ 2))"), n(50.0));
    }

    #[test]
    fn strings_logic_and_if() {
        assert_eq!(run("\"Hola \" + prop(\"Nombre\")"), s("Hola Ana"));
        assert_eq!(run("if(prop(\"Hecho\"), \"sí\", \"no\")"), s("sí"));
        assert_eq!(
            run("prop(\"Precio\") > 5 and not prop(\"Hecho\")"),
            Value::Bool(false)
        );
        assert_eq!(
            run("prop(\"Precio\") >= 10 ? \"caro\" : \"barato\""),
            s("caro")
        );
        assert_eq!(run("empty(prop(\"Nada\"))"), Value::Bool(true));
        assert_eq!(run("empty(0)"), Value::Bool(true));
        assert_eq!(run("length(upper(\"abc\"))"), n(3.0));
        assert_eq!(run("ifs(false, 1, false, 2, 3)"), n(3.0));
        assert_eq!(
            run("lets(a, \"Hello\", b, \"world\", a + \" \" + b)"),
            s("Hello world")
        );
        assert_eq!(run("repeat(\"0\", 4)"), s("0000"));
        assert_eq!(run("substring(\"Notion\", 3)"), s("ion"));
        assert_eq!(run("replaceAll(\"a1b22\", \"\\\\d\", \"#\")"), s("a#b##"));
        assert_eq!(run("test(\"abc123\", \"\\\\d+\")"), Value::Bool(true));
        assert_eq!(
            run("match(\"a1b22\", \"\\\\d+\")"),
            Value::List(vec![s("1"), s("22")])
        );
        assert_eq!(run("\"a,b,c\".split(\",\").length()"), n(3.0));
        assert_eq!(run("formatNumber(1234.5, \"usd\")"), s("$1,234.50"));
        assert_eq!(run("formatNumber(1234, \"usd\", 0)"), s("$1,234"));
    }

    #[test]
    fn lists() {
        assert_eq!(run("prop(\"Tags\").length()"), n(2.0));
        assert_eq!(
            run("map([1, 2, 3], current + index)"),
            Value::List(vec![n(1.0), n(3.0), n(5.0)])
        );
        assert_eq!(
            run("filter([1, 2, 3, 4], current % 2 == 0)"),
            Value::List(vec![n(2.0), n(4.0)])
        );
        assert_eq!(run("find([1, 5, 9], current > 3)"), n(5.0));
        assert_eq!(run("findIndex([1, 5, 9], current > 3)"), n(1.0));
        assert_eq!(run("some([1, 2], current > 1)"), Value::Bool(true));
        assert_eq!(run("every([1, 2], current > 1)"), Value::Bool(false));
        assert_eq!(run("sum([1, 2, 3], 4, 5)"), n(15.0));
        assert_eq!(run("median([1, 2, 3], 4)"), n(2.5));
        assert_eq!(run("[3, 1, 2].sort().first()"), n(1.0));
        assert_eq!(run("[1, 1, 2].unique().length()"), n(2.0));
        assert_eq!(run("[[1], [2, 3]].flat().length()"), n(3.0));
        assert_eq!(run("prop(\"Tags\").join(\"-\")"), s("a-b"));
        assert_eq!(run("includes(prop(\"Tags\"), \"b\")"), Value::Bool(true));
        assert_eq!(run("at([4, 5, 6], 1)"), n(5.0));
    }

    #[test]
    fn dates() {
        let d = |t: &str| Value::Date(parse_date(t).unwrap().0, t.len() > 10);
        assert_eq!(
            run("dateAdd(prop(\"Inicio\"), 1, \"months\")"),
            d("2026-02-28")
        );
        assert_eq!(
            run("dateBetween(\"2026-03-10\", prop(\"Inicio\"), \"days\")"),
            n(38.0)
        );
        assert_eq!(
            run("dateBetween(\"2030-01-01\", \"2022-09-07\", \"years\")"),
            n(7.0)
        );
        assert_eq!(run("month(prop(\"Inicio\"))"), n(1.0));
        assert_eq!(run("day(\"2026-01-31\")"), n(6.0)); // sábado
        assert_eq!(run("date(\"2026-01-31\")"), n(31.0));
        assert_eq!(
            run("formatDate(\"2026-03-05 17:09\", \"YYYY-MM-DD HH:mm\")"),
            s("2026-03-05 17:09")
        );
        assert_eq!(
            run("formatDate(\"2026-03-05\", \"D [de] MMMM, Y\")"),
            s("5 de Marzo, 2026")
        );
        assert_eq!(
            run("dateStart(dateRange(\"2026-01-01\", \"2026-01-09\"))"),
            d("2026-01-01")
        );
        assert_eq!(run("prop(\"Inicio\") < today() + 0"), Value::Bool(true));
        assert_eq!(
            run("fromTimestamp(timestamp(\"2026-01-31 10:20\"))"),
            d("2026-01-31 10:20")
        );
        assert_eq!(run("parseDate(\"2022-01-01\") < now()"), Value::Bool(true));
    }

    #[test]
    fn notion_due_date_formula() {
        // Fórmula real de Notion con propiedades de fórmula, fechas y style().
        let src = r#"if(prop("Due in formula")==0,style("Was Due Yesterday","red"),
if(prop("Due in formula")<0, prop("Due in formula")*-1 + " Days Past Due",
(if(prop("today?")==false, if((dateBetween(now(),prop("Due Date"), "Days")*-1 +1)==1, style("Due Tomorrow", "red"),("Due in " + (dateBetween(now(),prop("Due Date"), "Days")*-1 +1) + " Days")),(if(prop("today?")==true, "Due Today", "Due in " + dateBetween(now(),prop("Due Date"), "Days")*-1 +1 + " Days" ))))))"#;
        let due = (Local::now().date_naive() + Duration::days(4))
            .format("%Y-%m-%d")
            .to_string();
        let props = move |name: &str| match name {
            "Due in formula" => Value::Num(4.0),
            "today?" => Value::Bool(false),
            "Due Date" => parse_date_value(&due),
            _ => Value::Empty,
        };
        let v = eval(src, &props).unwrap();
        assert_eq!(strip_style(&v.text()), "Due in 4 Days");
        let props = |name: &str| match name {
            "Due in formula" => Value::Num(0.0),
            _ => Value::Empty,
        };
        let v = eval(src, &props).unwrap();
        assert_eq!(strip_style(&v.text()), "Was Due Yesterday");
        assert_eq!(
            style_runs(&v.text()),
            vec![("Was Due Yesterday".to_string(), vec!["red".to_string()])]
        );
    }

    #[test]
    fn notify_fires_only_when_true() {
        let none = |_: &str| Value::Empty;
        let (_, n) = eval_notices("notify(1 > 2, \"no\")", &none).unwrap();
        assert!(n.is_empty());
        let (v, n) =
            eval_notices("notify(2 > 1, \"Revisar \" + 3, \"2026-05-01\")", &none).unwrap();
        assert_eq!(v, s("Revisar 3"));
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].date, NaiveDate::from_ymd_opt(2026, 5, 1));
    }

    #[test]
    fn errors_are_reported() {
        let none = |_: &str| Value::Empty;
        assert!(eval("1 +", &none).is_err());
        assert!(eval("foo(1)", &none).is_err());
        assert!(eval("Precio * 2", &none).unwrap_err().contains("prop("));
        assert!(eval("1 / 0", &none).is_err());
        assert!(eval("test(\"a\", \"(\")", &none).is_err());
    }
}
