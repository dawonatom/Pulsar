//! Analizador de un subconjunto de LaTeX matemático (el habitual en notas): fracciones,
//! raíces, índices, letras griegas, operadores, delimitadores, acentos, matrices y casos.
//! Produce un árbol que la interfaz maqueta y dibuja.

use crate::i18n::tr;

/// Clase TeX de un átomo: decide el espacio que lo rodea.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// Variables: cursiva matemática.
    Italic,
    Roman,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Hat,
    Bar,
    Vec,
    Dot,
    Ddot,
    Tilde,
    Overline,
    Underline,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Atom {
        text: String,
        class: Class,
        font: Font,
    },
    Row(Vec<Node>),
    Scripts {
        base: Box<Node>,
        sup: Option<Box<Node>>,
        sub: Option<Box<Node>>,
    },
    Frac {
        num: Box<Node>,
        den: Box<Node>,
        /// Sin raya: \binom.
        line: bool,
    },
    Sqrt {
        index: Option<Box<Node>>,
        body: Box<Node>,
    },
    /// Operador grande (∑, ∫…). `limits`: índices encima y debajo.
    BigOp {
        sym: String,
        limits: bool,
    },
    /// Delimitadores que crecen con el contenido ("" = ninguno).
    Delim {
        open: String,
        close: String,
        body: Box<Node>,
    },
    Accent {
        kind: Accent,
        body: Box<Node>,
    },
    Matrix {
        rows: Vec<Vec<Node>>,
        open: String,
        close: String,
        /// Columnas alineadas a la izquierda (cases, aligned).
        left: bool,
    },
    /// Espacio en em.
    Space(f32),
    /// Texto normal (\text{…}).
    Text(String),
    /// Varias líneas (separadas con \\ fuera de un entorno).
    Lines(Vec<Node>),
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Cmd(String),
    Char(char),
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    Newline,
}

fn tokenize(src: &str) -> Vec<Tok> {
    let mut out = vec![];
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        i += 1;
        match c {
            '\\' => {
                if i < cs.len() && cs[i].is_ascii_alphabetic() {
                    let start = i;
                    while i < cs.len() && cs[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    out.push(Tok::Cmd(cs[start..i].iter().collect()));
                } else if i < cs.len() {
                    if cs[i] == '\\' {
                        out.push(Tok::Newline);
                    } else {
                        out.push(Tok::Cmd(cs[i].to_string()));
                    }
                    i += 1;
                }
            }
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '^' => out.push(Tok::Sup),
            '_' => out.push(Tok::Sub),
            '&' => out.push(Tok::Amp),
            '%' => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
            }
            c if c.is_whitespace() => out.push(Tok::Char(' ')),
            c => out.push(Tok::Char(c)),
        }
    }
    out
}

fn atom(text: &str, class: Class) -> Node {
    Node::Atom {
        text: text.into(),
        class,
        font: Font::Roman,
    }
}

fn greek(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" => "ρ",
        "varrho" => "ϱ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        _ => return None,
    })
}

fn symbol(name: &str) -> Option<(&'static str, Class)> {
    use Class::*;
    Some(match name {
        // Binarios
        "pm" => ("±", Bin),
        "mp" => ("∓", Bin),
        "times" => ("×", Bin),
        "div" => ("÷", Bin),
        "cdot" => ("⋅", Bin),
        "ast" => ("∗", Bin),
        "star" => ("⋆", Bin),
        "circ" => ("∘", Bin),
        "bullet" => ("∙", Bin),
        "oplus" => ("⊕", Bin),
        "otimes" => ("⊗", Bin),
        "cup" => ("∪", Bin),
        "cap" => ("∩", Bin),
        "setminus" => ("∖", Bin),
        "wedge" | "land" => ("∧", Bin),
        "vee" | "lor" => ("∨", Bin),
        // Relaciones
        "leq" | "le" => ("≤", Rel),
        "geq" | "ge" => ("≥", Rel),
        "neq" | "ne" => ("≠", Rel),
        "approx" => ("≈", Rel),
        "equiv" => ("≡", Rel),
        "sim" => ("∼", Rel),
        "simeq" => ("≃", Rel),
        "cong" => ("≅", Rel),
        "propto" => ("∝", Rel),
        "ll" => ("≪", Rel),
        "gg" => ("≫", Rel),
        "in" => ("∈", Rel),
        "notin" => ("∉", Rel),
        "ni" => ("∋", Rel),
        "subset" => ("⊂", Rel),
        "supset" => ("⊃", Rel),
        "subseteq" => ("⊆", Rel),
        "supseteq" => ("⊇", Rel),
        "perp" => ("⊥", Rel),
        "parallel" => ("∥", Rel),
        "mid" => ("∣", Rel),
        "to" | "rightarrow" => ("→", Rel),
        "leftarrow" | "gets" => ("←", Rel),
        "leftrightarrow" => ("↔", Rel),
        "Rightarrow" | "implies" => ("⇒", Rel),
        "Leftarrow" => ("⇐", Rel),
        "Leftrightarrow" | "iff" => ("⇔", Rel),
        "mapsto" => ("↦", Rel),
        "longrightarrow" => ("⟶", Rel),
        "uparrow" => ("↑", Rel),
        "downarrow" => ("↓", Rel),
        // Ordinarios
        "infty" => ("∞", Ord),
        "partial" => ("∂", Ord),
        "nabla" => ("∇", Ord),
        "forall" => ("∀", Ord),
        "exists" => ("∃", Ord),
        "nexists" => ("∄", Ord),
        "emptyset" | "varnothing" => ("∅", Ord),
        "neg" | "lnot" => ("¬", Ord),
        "angle" => ("∠", Ord),
        "triangle" => ("△", Ord),
        "hbar" => ("ℏ", Ord),
        "ell" => ("ℓ", Ord),
        "Re" => ("ℜ", Ord),
        "Im" => ("ℑ", Ord),
        "aleph" => ("ℵ", Ord),
        "prime" => ("′", Ord),
        "degree" => ("°", Ord),
        "ldots" | "dots" => ("…", Inner),
        "cdots" => ("⋯", Inner),
        "vdots" => ("⋮", Ord),
        "ddots" => ("⋱", Ord),
        "therefore" => ("∴", Rel),
        "because" => ("∵", Rel),
        "langle" => ("⟨", Open),
        "rangle" => ("⟩", Close),
        "lfloor" => ("⌊", Open),
        "rfloor" => ("⌋", Close),
        "lceil" => ("⌈", Open),
        "rceil" => ("⌉", Close),
        "{" | "lbrace" => ("{", Open),
        "}" | "rbrace" => ("}", Close),
        "|" | "Vert" => ("‖", Ord),
        "vert" => ("|", Ord),
        "%" => ("%", Ord),
        "$" => ("$", Ord),
        "#" => ("#", Ord),
        "&" => ("&", Ord),
        "_" => ("_", Ord),
        _ => return None,
    })
}

// "Inner" no es una clase de TeX aparte aquí: se trata como ordinario.
#[allow(non_upper_case_globals)]
const Inner: Class = Class::Ord;

fn big_op(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "sum" => ("∑", true),
        "prod" => ("∏", true),
        "coprod" => ("∐", true),
        "bigcup" => ("⋃", true),
        "bigcap" => ("⋂", true),
        "bigoplus" => ("⨁", true),
        "bigotimes" => ("⨂", true),
        "int" => ("∫", false),
        "iint" => ("∬", false),
        "iiint" => ("∭", false),
        "oint" => ("∮", false),
        _ => return None,
    })
}

/// Funciones que se escriben en redonda; las de `limits` llevan índices debajo.
fn function(name: &str) -> Option<bool> {
    Some(match name {
        "lim" | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "limsup" | "liminf" | "argmax"
        | "argmin" => true,
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan" | "sinh"
        | "cosh" | "tanh" | "log" | "ln" | "lg" | "exp" | "deg" | "dim" | "ker" | "arg" | "hom"
        | "Pr" | "mod" => false,
        _ => return None,
    })
}

fn delim_name(t: &Tok) -> Option<&'static str> {
    Some(match t {
        Tok::Char('(') => "(",
        Tok::Char(')') => ")",
        Tok::Char('[') => "[",
        Tok::Char(']') => "]",
        Tok::Char('|') => "|",
        Tok::Char('.') => "",
        Tok::Char('/') => "/",
        Tok::Cmd(c) => match c.as_str() {
            "{" | "lbrace" => "{",
            "}" | "rbrace" => "}",
            "|" | "Vert" => "‖",
            "vert" | "lvert" | "rvert" => "|",
            "langle" => "⟨",
            "rangle" => "⟩",
            "lfloor" => "⌊",
            "rfloor" => "⌋",
            "lceil" => "⌈",
            "rceil" => "⌉",
            _ => return None,
        },
        _ => return None,
    })
}

/// Letra en pizarra (\mathbb) o caligráfica (\mathcal).
fn styled_char(c: char, bb: bool) -> char {
    if bb {
        let special = match c {
            'C' => Some('ℂ'),
            'H' => Some('ℍ'),
            'N' => Some('ℕ'),
            'P' => Some('ℙ'),
            'Q' => Some('ℚ'),
            'R' => Some('ℝ'),
            'Z' => Some('ℤ'),
            _ => None,
        };
        if let Some(s) = special {
            return s;
        }
        if c.is_ascii_uppercase() {
            return char::from_u32(0x1D538 + (c as u32 - 'A' as u32)).unwrap_or(c);
        }
        if c.is_ascii_digit() {
            return char::from_u32(0x1D7D8 + (c as u32 - '0' as u32)).unwrap_or(c);
        }
        c
    } else {
        let special = match c {
            'B' => Some('ℬ'),
            'E' => Some('ℰ'),
            'F' => Some('ℱ'),
            'H' => Some('ℋ'),
            'I' => Some('ℐ'),
            'L' => Some('ℒ'),
            'M' => Some('ℳ'),
            'R' => Some('ℛ'),
            _ => None,
        };
        if let Some(s) = special {
            return s;
        }
        if c.is_ascii_uppercase() {
            return char::from_u32(0x1D49C + (c as u32 - 'A' as u32)).unwrap_or(c);
        }
        c
    }
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

type R<T> = Result<T, String>;

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn skip_ws(&mut self) {
        while self.peek() == Some(&Tok::Char(' ')) {
            self.pos += 1;
        }
    }

    /// Lista de átomos hasta `}` / `\right` / `&` / `\\` / `\end` / fin.
    fn row(&mut self) -> R<Vec<Node>> {
        let mut out: Vec<Node> = vec![];
        loop {
            self.skip_ws();
            match self.peek() {
                None | Some(Tok::Close) | Some(Tok::Amp) | Some(Tok::Newline) => break,
                Some(Tok::Cmd(c)) if c == "right" || c == "end" => break,
                Some(Tok::Sup) | Some(Tok::Sub) => {
                    let base = out.pop().unwrap_or(Node::Row(vec![]));
                    let n = self.scripts(base)?;
                    out.push(n);
                }
                Some(Tok::Char('\'')) => {
                    self.pos += 1;
                    let base = out.pop().unwrap_or(Node::Row(vec![]));
                    let mut primes = "′".to_string();
                    while self.peek() == Some(&Tok::Char('\'')) {
                        self.pos += 1;
                        primes.push('′');
                    }
                    out.push(Node::Scripts {
                        base: Box::new(base),
                        sup: Some(Box::new(atom(&primes, Class::Ord))),
                        sub: None,
                    });
                }
                _ => {
                    if let Some(n) = self.atom()? {
                        // Cifras seguidas forman un solo número (3.14).
                        if let (
                            Some(Node::Atom {
                                text: prev,
                                font: Font::Roman,
                                class: Class::Ord,
                            }),
                            Node::Atom {
                                text: cur,
                                font: Font::Roman,
                                class: Class::Ord,
                            },
                        ) = (out.last_mut(), &n)
                            && prev.chars().all(|c| c.is_ascii_digit() || c == '.')
                            && cur.chars().all(|c| c.is_ascii_digit() || c == '.')
                        {
                            prev.push_str(cur);
                            continue;
                        }
                        out.push(n);
                    }
                }
            }
        }
        Ok(out)
    }

    fn scripts(&mut self, base: Node) -> R<Node> {
        match base {
            // f'^2: el superíndice se suma a las primas ya puestas.
            Node::Scripts { base, sup, sub } => self.scripts_on(*base, sup, sub),
            other => self.scripts_on(other, None, None),
        }
    }

    fn scripts_on(
        &mut self,
        base: Node,
        mut sup: Option<Box<Node>>,
        mut sub: Option<Box<Node>>,
    ) -> R<Node> {
        while let Some(t) = self.peek().cloned() {
            match t {
                Tok::Sup => {
                    self.pos += 1;
                    if sup.is_some() {
                        return Err(tr("latex.double_superscript_use_braces_e").into());
                    }
                    sup = Some(Box::new(self.argument()?));
                }
                Tok::Sub => {
                    self.pos += 1;
                    if sub.is_some() {
                        return Err(tr("latex.double_subscript_use_braces_e").into());
                    }
                    sub = Some(Box::new(self.argument()?));
                }
                Tok::Char(' ') => self.pos += 1,
                _ => break,
            }
        }
        Ok(Node::Scripts {
            base: Box::new(base),
            sup,
            sub,
        })
    }

    /// Argumento de un comando: grupo `{…}` o un solo átomo.
    fn argument(&mut self) -> R<Node> {
        self.skip_ws();
        match self.peek() {
            Some(Tok::Open) => {
                self.pos += 1;
                let r = self.row()?;
                self.expect_close()?;
                Ok(Node::Row(r))
            }
            None => Err(tr("latex.missing_an_argument_at_the").into()),
            _ => self
                .atom()?
                .ok_or_else(|| tr("latex.missing_an_argument").to_string()),
        }
    }

    fn expect_close(&mut self) -> R<()> {
        match self.next() {
            Some(Tok::Close) => Ok(()),
            _ => Err(tr("latex.missing_a_closing_brace").into()),
        }
    }

    /// Texto literal entre llaves (\text{…}, nombres de entornos).
    fn raw_group(&mut self) -> R<String> {
        self.skip_ws();
        if self.next() != Some(Tok::Open) {
            return Err(tr("latex.expected").into());
        }
        let mut s = String::new();
        let mut depth = 0;
        loop {
            match self.next() {
                None => return Err(tr("latex.missing_a_closing_brace").into()),
                Some(Tok::Close) if depth == 0 => break,
                Some(Tok::Close) => {
                    depth -= 1;
                    s.push('}');
                }
                Some(Tok::Open) => {
                    depth += 1;
                    s.push('{');
                }
                Some(Tok::Char(c)) => s.push(c),
                Some(Tok::Cmd(c)) => match c.as_str() {
                    "{" | "}" | "%" | "$" | "#" | "&" | "_" => s.push_str(&c),
                    " " | "," | ";" => s.push(' '),
                    other => {
                        s.push('\\');
                        s.push_str(other)
                    }
                },
                Some(Tok::Sup) => s.push('^'),
                Some(Tok::Sub) => s.push('_'),
                Some(Tok::Amp) => s.push('&'),
                Some(Tok::Newline) => s.push(' '),
            }
        }
        Ok(s)
    }

    fn with_font(n: Node, f: Font) -> Node {
        match n {
            Node::Atom { text, class, .. } => Node::Atom {
                text,
                class,
                font: f,
            },
            Node::Row(v) => Node::Row(v.into_iter().map(|x| Self::with_font(x, f)).collect()),
            Node::Scripts { base, sup, sub } => Node::Scripts {
                base: Box::new(Self::with_font(*base, f)),
                sup,
                sub,
            },
            other => other,
        }
    }

    fn map_chars(n: Node, bb: bool) -> Node {
        match n {
            Node::Atom { text, class, .. } => Node::Atom {
                text: text.chars().map(|c| styled_char(c, bb)).collect(),
                class,
                font: Font::Roman,
            },
            Node::Row(v) => Node::Row(v.into_iter().map(|x| Self::map_chars(x, bb)).collect()),
            other => other,
        }
    }

    fn atom(&mut self) -> R<Option<Node>> {
        let Some(t) = self.next() else {
            return Ok(None);
        };
        Ok(Some(match t {
            Tok::Open => {
                let r = self.row()?;
                self.expect_close()?;
                Node::Row(r)
            }
            Tok::Close => return Err(tr("latex.unexpected_closing_brace").into()),
            Tok::Char(c) => {
                let class = match c {
                    '+' | '*' => Class::Bin,
                    '-' => return Ok(Some(atom("−", Class::Bin))),
                    '=' | '<' | '>' | ':' => Class::Rel,
                    '(' | '[' => Class::Open,
                    ')' | ']' => Class::Close,
                    ',' | ';' => Class::Punct,
                    _ => Class::Ord,
                };
                Node::Atom {
                    text: c.to_string(),
                    class,
                    font: if c.is_alphabetic() {
                        Font::Italic
                    } else {
                        Font::Roman
                    },
                }
            }
            Tok::Cmd(name) => return self.command(&name).map(Some),
            Tok::Sup | Tok::Sub => return Err(tr("latex.index_without_a_base").into()),
            Tok::Amp => return Err(tr("latex.outside_a_matrix").into()),
            Tok::Newline => return Ok(None),
        }))
    }

    fn command(&mut self, name: &str) -> R<Node> {
        if let Some(g) = greek(name) {
            let upper = name.chars().next().is_some_and(|c| c.is_uppercase());
            return Ok(Node::Atom {
                text: g.into(),
                class: Class::Ord,
                font: if upper { Font::Roman } else { Font::Italic },
            });
        }
        if let Some((s, class)) = symbol(name) {
            return Ok(atom(s, class));
        }
        if let Some((s, limits)) = big_op(name) {
            return Ok(Node::BigOp {
                sym: s.into(),
                limits,
            });
        }
        if let Some(limits) = function(name) {
            return Ok(if limits {
                Node::BigOp {
                    sym: name.into(),
                    limits: true,
                }
            } else {
                atom(name, Class::Op)
            });
        }
        let space = |em: f32| Ok(Node::Space(em));
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.argument()?;
                let den = self.argument()?;
                Ok(Node::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                    line: true,
                })
            }
            "binom" | "dbinom" | "tbinom" | "choose" => {
                let num = self.argument()?;
                let den = self.argument()?;
                Ok(Node::Delim {
                    open: "(".into(),
                    close: ")".into(),
                    body: Box::new(Node::Frac {
                        num: Box::new(num),
                        den: Box::new(den),
                        line: false,
                    }),
                })
            }
            "sqrt" => {
                self.skip_ws();
                let index = if self.peek() == Some(&Tok::Char('[')) {
                    self.pos += 1;
                    let mut v = vec![];
                    loop {
                        self.skip_ws();
                        match self.peek() {
                            None => return Err(tr("latex.missing_in_sqrt").into()),
                            Some(Tok::Char(']')) => {
                                self.pos += 1;
                                break;
                            }
                            _ => {
                                if let Some(a) = self.atom()? {
                                    v.push(a)
                                }
                            }
                        }
                    }
                    Some(Box::new(Node::Row(v)))
                } else {
                    None
                };
                let body = self.argument()?;
                Ok(Node::Sqrt {
                    index,
                    body: Box::new(body),
                })
            }
            "left" => {
                self.skip_ws();
                let open = self
                    .next()
                    .as_ref()
                    .and_then(delim_name)
                    .ok_or(tr("latex.invalid_delimiter_after_left"))?;
                let body = self.row()?;
                match self.next() {
                    Some(Tok::Cmd(c)) if c == "right" => {}
                    _ => return Err(tr("latex.missing_right_to_close_left").into()),
                }
                self.skip_ws();
                let close = self
                    .next()
                    .as_ref()
                    .and_then(delim_name)
                    .ok_or(tr("latex.invalid_delimiter_after_right"))?;
                Ok(Node::Delim {
                    open: open.into(),
                    close: close.into(),
                    body: Box::new(Node::Row(body)),
                })
            }
            "right" => Err(tr("latex.right_without_left").into()),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" => {
                self.skip_ws();
                let d = self
                    .next()
                    .as_ref()
                    .and_then(delim_name)
                    .ok_or(tr("latex.invalid_delimiter"))?;
                Ok(atom(d, Class::Ord))
            }
            "text" | "textrm" | "mbox" | "textnormal" | "operatorname" => {
                let s = self.raw_group()?;
                Ok(if name == "operatorname" {
                    atom(&s, Class::Op)
                } else {
                    Node::Text(s)
                })
            }
            "textbf" => Ok(Node::Text(self.raw_group()?)),
            "mathrm" => Ok(Self::with_font(self.argument()?, Font::Roman)),
            "mathit" => Ok(Self::with_font(self.argument()?, Font::Italic)),
            "mathbf" | "boldsymbol" | "bm" => Ok(Self::with_font(self.argument()?, Font::Bold)),
            "mathbb" => Ok(Self::map_chars(self.argument()?, true)),
            "mathcal" | "mathscr" => Ok(Self::map_chars(self.argument()?, false)),
            "hat" | "widehat" => self.accent(Accent::Hat),
            "bar" => self.accent(Accent::Bar),
            "overline" => self.accent(Accent::Overline),
            "underline" => self.accent(Accent::Underline),
            "vec" | "overrightarrow" => self.accent(Accent::Vec),
            "dot" => self.accent(Accent::Dot),
            "ddot" => self.accent(Accent::Ddot),
            "tilde" | "widetilde" => self.accent(Accent::Tilde),
            "," | "thinspace" => space(3.0 / 18.0),
            ":" | ">" | "medspace" => space(4.0 / 18.0),
            ";" | "thickspace" => space(5.0 / 18.0),
            " " => space(0.3),
            "!" => space(-3.0 / 18.0),
            "quad" => space(1.0),
            "qquad" => space(2.0),
            "displaystyle" | "textstyle" | "limits" | "nolimits" => Ok(Node::Row(vec![])),
            "begin" => self.environment(),
            "end" => Err(tr("latex.end_without_begin").into()),
            other => Err(crate::i18n::tr_args(
                "latex.unknown_command",
                &[("other", other.to_string())],
            )),
        }
    }

    fn accent(&mut self, kind: Accent) -> R<Node> {
        Ok(Node::Accent {
            kind,
            body: Box::new(self.argument()?),
        })
    }

    fn environment(&mut self) -> R<Node> {
        let env = self.raw_group()?;
        let (open, close, left) = match env.as_str() {
            "matrix" | "smallmatrix" => ("", "", false),
            "pmatrix" => ("(", ")", false),
            "bmatrix" => ("[", "]", false),
            "Bmatrix" => ("{", "}", false),
            "vmatrix" => ("|", "|", false),
            "Vmatrix" => ("‖", "‖", false),
            "cases" => ("{", "", true),
            "aligned" | "align" | "align*" | "split" | "gathered" | "array" | "eqnarray" => {
                ("", "", true)
            }
            other => {
                return Err(crate::i18n::tr_args(
                    "latex.unknown_environment",
                    &[("other", other.to_string())],
                ));
            }
        };
        if env == "array" {
            // Especificación de columnas: se ignora.
            let _ = self.raw_group();
        }
        let mut rows: Vec<Vec<Node>> = vec![vec![]];
        loop {
            let cell = self.row()?;
            rows.last_mut().unwrap().push(Node::Row(cell));
            match self.next() {
                Some(Tok::Amp) => {}
                Some(Tok::Newline) => rows.push(vec![]),
                Some(Tok::Cmd(c)) if c == "end" => {
                    let e = self.raw_group()?;
                    if e != env {
                        return Err(crate::i18n::tr_args(
                            "latex.begin_is_closed_with_end",
                            &[("env", env.to_string()), ("e", e.to_string())],
                        ));
                    }
                    break;
                }
                Some(Tok::Close) => return Err(tr("latex.unexpected_closing_brace").into()),
                _ => {
                    return Err(crate::i18n::tr_args(
                        "latex.missing_end",
                        &[("env", env.to_string())],
                    ));
                }
            }
        }
        // Una fila final vacía (\\ antes de \end) no cuenta.
        if rows.len() > 1
            && rows
                .last()
                .is_some_and(|r| r.iter().all(|c| matches!(c, Node::Row(v) if v.is_empty())))
        {
            rows.pop();
        }
        Ok(Node::Matrix {
            rows,
            open: open.into(),
            close: close.into(),
            left,
        })
    }
}

/// Analiza una fórmula. Varias líneas separadas por `\\` dan `Node::Lines`.
pub fn parse(src: &str) -> Result<Node, String> {
    let mut p = Parser {
        toks: tokenize(src),
        pos: 0,
    };
    let mut lines = vec![];
    loop {
        let r = p.row()?;
        lines.push(Node::Row(r));
        match p.next() {
            None => break,
            Some(Tok::Newline) => {}
            Some(Tok::Close) => return Err(tr("latex.unexpected_closing_brace").into()),
            Some(Tok::Amp) => return Err(tr("latex.outside_a_matrix_use_begin").into()),
            Some(Tok::Cmd(c)) if c == "right" => return Err(tr("latex.right_without_left").into()),
            Some(Tok::Cmd(c)) if c == "end" => return Err(tr("latex.end_without_begin").into()),
            Some(_) => return Err(tr("latex.invalid_expression").into()),
        }
    }
    Ok(if lines.len() == 1 {
        lines.pop().unwrap()
    } else {
        Node::Lines(lines)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_formulas() {
        for src in [
            r"E = mc^2",
            r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
            r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
            r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}",
            r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
            r"\left( \frac{a}{b} \right)^2 \leq \mathbb{R}",
            r"f'(x) = \begin{cases} 1 & x > 0 \\ 0 & \text{si no} \end{cases}",
            r"A = \begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\vec{v} \cdot \hat{n} = \| v \| \cos\theta",
            r"\binom{n}{k} \sqrt[3]{x}",
            r"a \\ b",
        ] {
            assert!(parse(src).is_ok(), "{src}: {:?}", parse(src));
        }
    }

    #[test]
    fn structure_and_errors() {
        let Node::Row(v) = parse("12.5x^2").unwrap() else {
            panic!()
        };
        assert_eq!(v.len(), 2, "el número se agrupa: {v:?}");
        assert!(matches!(&v[1], Node::Scripts { sup: Some(_), .. }));
        assert!(parse(r"\frac{a}{b").is_err());
        assert!(parse(r"\foo").unwrap_err().contains("desconocido"));
        assert!(parse("x^2^3").is_err());
        assert!(parse(r"\left( x").is_err());
        assert!(matches!(parse("a \\\\ b").unwrap(), Node::Lines(l) if l.len() == 2));
    }
}
