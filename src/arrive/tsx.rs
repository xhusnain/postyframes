use std::rc::Rc;

pub enum E {
    Num(f64),
    Str(String),
    Bool(bool),
    Null,
    Undefined,
    Template(Vec<E>),
    Ident(String, u32),
    Array(Vec<E>),
    Object(Vec<(Key, E)>),
    Spread(Box<E>),
    Member(Box<E>, String, u32),
    Index(Box<E>, Box<E>),
    Call(Box<E>, Vec<E>, u32),
    New(u32),
    Unary(&'static str, Box<E>),
    Binary(&'static str, Box<E>, Box<E>),
    Cond(Box<E>, Box<E>, Box<E>),
    Assign(&'static str, Box<E>, Box<E>),
    Func(Rc<Func>),
    Jsx(Box<Jsx>),
}

pub enum Key {
    Name(String),
    Computed(E),
    Spread,
}

pub struct Func {
    pub params: Vec<Pat>,
    pub body: Vec<S>,
}

pub enum Pat {
    Name(String),
    Object(Vec<(String, Pat)>, Option<String>),
    Array(Vec<Option<Pat>>),
    Default(Box<Pat>, Box<E>),
}

pub enum S {
    Let(Pat, E),
    Return(E),
    If(E, Vec<S>, Vec<S>),
    Expr(E),
    ForOf(Pat, E, Vec<S>),
    For(Vec<S>, E, E, Vec<S>),
    Block(Vec<S>),
    Skipped(&'static str, u32),
}

pub struct Jsx {
    pub tag: String,
    pub attrs: Vec<(String, E)>,
    pub kids: Vec<E>,
    pub line: u32,
}

#[derive(Default)]
pub struct Module {
    pub imports: Vec<(String, String, String)>,
    pub values: Vec<(String, Rc<E>)>,
}

const BINARY: [&[&str]; 10] = [
    &["??"],
    &["||"],
    &["&&"],
    &["|", "^"],
    &["&"],
    &["===", "!==", "==", "!="],
    &["<=", ">=", "<", ">", "instanceof", "in"],
    &["<<", ">>"],
    &["+", "-"],
    &["**", "*", "/", "%"],
];

const LONG: [&str; 24] = [">>>=", "===", "!==", "**=", "&&=", "||=", "??=", "...", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "**"];

struct P<'a> {
    src: &'a str,
    at: usize,
    deep: u32,
}

type R<T> = Result<T, String>;

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

impl<'a> P<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.at..]
    }

    fn line(&self) -> u32 {
        self.src[..self.at].bytes().filter(|b| *b == b'\n').count() as u32 + 1
    }

    fn fail<T>(&self, what: &str) -> R<T> {
        Err(format!("line {}: {what}", self.line()))
    }

    fn space(&mut self) {
        loop {
            let r = self.rest();
            let t = r.trim_start();
            self.at += r.len() - t.len();
            if let Some(c) = t.strip_prefix("//") {
                self.at += 2 + c.find('\n').unwrap_or(c.len());
            } else if let Some(c) = t.strip_prefix("/*") {
                self.at += 2 + c.find("*/").map_or(c.len(), |k| k + 2);
            } else {
                return;
            }
        }
    }

    fn peek(&mut self) -> &'a str {
        self.space();
        let r = self.rest();
        let Some(c) = r.chars().next() else { return "" };
        if word_char(c) {
            let n = r.find(|c| !word_char(c)).unwrap_or(r.len());
            return &r[..n];
        }
        if let Some(op) = LONG.iter().find(|op| r.starts_with(**op)) {
            return &r[..op.len()];
        }
        &r[..c.len_utf8()]
    }

    fn take(&mut self, what: &str) -> bool {
        let t = self.peek();
        let yes = t == what;
        if yes {
            self.at += what.len();
        }
        yes
    }

    fn need(&mut self, what: &str) -> R<()> {
        if self.take(what) {
            return Ok(());
        }
        let found = self.peek();
        self.fail(&format!("expected {what} but found {found}"))
    }

    fn word(&mut self) -> R<String> {
        let t = self.peek();
        if t.chars().next().is_some_and(|c| word_char(c) && !c.is_ascii_digit()) {
            self.at += t.len();
            return Ok(t.to_string());
        }
        self.fail(&format!("expected a name but found {t}"))
    }

    fn string(&mut self) -> R<String> {
        self.space();
        let Some(q) = self.rest().chars().next().filter(|c| matches!(c, '"' | '\'')) else { return self.fail("expected a string") };
        self.at += 1;
        let mut out = String::new();
        let mut chars = self.rest().chars();
        while let Some(c) = chars.next() {
            if c == q {
                self.at = self.src.len() - chars.as_str().len();
                return Ok(out);
            }
            if c == '\\' {
                out.extend(escaped(&mut chars));
            } else {
                out.push(c);
            }
        }
        self.fail("a string does not end")
    }

    fn skip_type(&mut self) {
        let mut depth = 0i32;
        let mut after = true;
        loop {
            let t = self.peek();
            match t {
                "" => return,
                "{" if depth == 0 && !after => return,
                "(" | "[" | "{" | "<" => depth += 1,
                ")" | "]" | "}" | ">" => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
                "=" | "," | ";" | "=>" if depth == 0 => {
                    if t == "=>" && self.src[..self.at].trim_end().ends_with(')') {
                        self.at += 2;
                        after = true;
                        continue;
                    }
                    return;
                }
                "\"" | "'" => {
                    let _ = self.string();
                    after = false;
                    continue;
                }
                _ => {}
            }
            let joins = matches!(t, "|" | "&" | "." | ":" | "keyof" | "typeof" | "extends" | "readonly" | "=>");
            if depth == 0 && !after && !joins && !matches!(t, "(" | "[" | "<" | ")" | "]" | "}" | ">") && t.chars().next().is_some_and(word_char) {
                return;
            }
            after = joins;
            self.at += t.len();
        }
    }

    fn generics(&mut self) {
        if self.peek().starts_with('<') {
            let mut depth = 0;
            while let Some(c) = self.rest().chars().next() {
                self.at += c.len_utf8();
                match c {
                    '<' => depth += 1,
                    '>' if !self.src[..self.at - 1].ends_with('=') => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn pattern(&mut self) -> R<Pat> {
        if self.take("{") {
            let (mut all, mut rest) = (vec![], None);
            while !self.take("}") {
                if self.take("...") {
                    rest = Some(self.word()?);
                } else {
                    let key = if matches!(self.peek(), "\"" | "'") { self.string()? } else { self.word()? };
                    let mut pat = if self.take(":") { self.pattern()? } else { Pat::Name(key.clone()) };
                    if self.take("=") {
                        pat = Pat::Default(Box::new(pat), Box::new(self.expr()?));
                    }
                    all.push((key, pat));
                }
                self.take(",");
            }
            return Ok(Pat::Object(all, rest));
        }
        if self.take("[") {
            let mut all = vec![];
            while !self.take("]") {
                if self.take(",") {
                    all.push(None);
                    continue;
                }
                self.take("...");
                let mut pat = self.pattern()?;
                if self.take("=") {
                    pat = Pat::Default(Box::new(pat), Box::new(self.expr()?));
                }
                all.push(Some(pat));
                self.take(",");
            }
            return Ok(Pat::Array(all));
        }
        Ok(Pat::Name(self.word()?))
    }

    fn params(&mut self) -> R<Vec<Pat>> {
        self.need("(")?;
        let mut all = vec![];
        while !self.take(")") {
            self.take("...");
            let mut p = self.pattern()?;
            self.take("?");
            if self.take(":") {
                self.skip_type();
            }
            if self.take("=") {
                p = Pat::Default(Box::new(p), Box::new(self.expr()?));
            }
            all.push(p);
            self.take(",");
        }
        Ok(all)
    }

    fn block(&mut self) -> R<Vec<S>> {
        self.need("{")?;
        let mut all = vec![];
        while !self.take("}") {
            if self.peek().is_empty() {
                return self.fail("a block does not end");
            }
            all.extend(self.statement()?);
        }
        Ok(all)
    }

    fn body(&mut self) -> R<Vec<S>> {
        if self.peek() == "{" { self.block() } else { self.statement() }
    }

    fn function(&mut self) -> R<(Option<String>, Func)> {
        self.take("*");
        let name = if self.peek() == "(" || self.peek() == "<" { None } else { Some(self.word()?) };
        self.generics();
        let params = self.params()?;
        if self.take(":") {
            self.skip_type();
        }
        Ok((name, Func { params, body: self.block()? }))
    }

    fn statement(&mut self) -> R<Vec<S>> {
        let line = self.line();
        let t = self.peek();
        Ok(match t {
            ";" => {
                self.at += 1;
                vec![]
            }
            "const" | "let" | "var" => {
                self.at += t.len();
                let mut all = vec![];
                loop {
                    let p = self.pattern()?;
                    self.take("!");
                    if self.take(":") {
                        self.skip_type();
                    }
                    let v = if self.take("=") { self.expr()? } else { E::Undefined };
                    all.push(S::Let(p, v));
                    if !self.take(",") {
                        break;
                    }
                }
                self.take(";");
                all
            }
            "return" => {
                self.at += 6;
                let after = self.rest();
                let bare = after.trim_start_matches([' ', '\t']).starts_with(['\n', '\r', ';', '}']);
                let v = if bare { E::Undefined } else { self.expr()? };
                self.take(";");
                vec![S::Return(v)]
            }
            "if" => {
                self.at += 2;
                self.need("(")?;
                let c = self.expr()?;
                self.need(")")?;
                let a = self.body()?;
                let b = if self.take("else") { self.body()? } else { vec![] };
                vec![S::If(c, a, b)]
            }
            "for" => {
                self.at += 3;
                self.need("(")?;
                let mark = self.at;
                let kind = self.peek();
                if matches!(kind, "const" | "let" | "var") {
                    self.at += kind.len();
                    let p = self.pattern()?;
                    if self.take("of") {
                        let over = self.expr()?;
                        self.need(")")?;
                        return Ok(vec![S::ForOf(p, over, self.body()?)]);
                    }
                }
                self.at = mark;
                let first = self.statement()?;
                let test = self.expr()?;
                self.need(";")?;
                let step = self.expr()?;
                self.need(")")?;
                vec![S::For(first, test, step, self.body()?)]
            }
            "{" => vec![S::Block(self.block()?)],
            "function" => {
                self.at += 8;
                let (name, f) = self.function()?;
                vec![S::Let(Pat::Name(name.unwrap_or_default()), E::Func(Rc::new(f)))]
            }
            "while" | "do" | "switch" | "try" => {
                self.at += t.len();
                let what = match t {
                    "switch" => "a switch statement",
                    "try" => "a try statement",
                    _ => "a while loop",
                };
                if self.peek() == "(" {
                    self.balanced();
                }
                self.balanced();
                while self.take("catch") || self.take("finally") || self.take("while") {
                    if self.peek() == "(" {
                        self.balanced();
                    }
                    if self.peek() == "{" {
                        self.balanced();
                    }
                }
                vec![S::Skipped(what, line)]
            }
            "type" | "interface" if self.rest()[t.len()..].trim_start().starts_with(word_char) => {
                self.declaration();
                vec![]
            }
            _ => {
                let v = self.expr()?;
                self.take(";");
                vec![S::Expr(v)]
            }
        })
    }

    fn balanced(&mut self) {
        let mut depth = 0;
        loop {
            let t = self.peek();
            match t {
                "" => return,
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                "\"" | "'" => {
                    if self.string().is_ok() {
                        continue;
                    }
                }
                _ => {}
            }
            self.at += t.len();
            if depth <= 0 {
                return;
            }
        }
    }

    fn declaration(&mut self) {
        let interface = self.take("interface");
        if !interface {
            self.take("type");
        }
        let _ = self.word();
        self.generics();
        if interface {
            while !matches!(self.peek(), "{" | "") {
                self.at += self.peek().len();
            }
            self.balanced();
        } else if self.take("=") {
            self.take("|");
            self.skip_type();
        }
        self.take(";");
    }

    fn expr(&mut self) -> R<E> {
        self.deep += 1;
        if self.deep > 200 {
            return self.fail("the code is nested too deeply");
        }
        let e = self.assign();
        self.deep -= 1;
        e
    }

    fn arrow(&mut self) -> Option<R<E>> {
        let mark = self.at;
        self.take("async");
        self.generics();
        let params = if self.peek() == "(" {
            let p = self.params();
            if p.is_ok() && self.take(":") {
                self.skip_type();
            }
            p.ok()
        } else {
            self.word().ok().map(|w| vec![Pat::Name(w)])
        };
        match params {
            Some(params) if self.take("=>") => {
                let body = if self.peek() == "{" { self.block() } else { self.expr().map(|e| vec![S::Return(e)]) };
                Some(body.map(|body| E::Func(Rc::new(Func { params, body }))))
            }
            _ => {
                self.at = mark;
                None
            }
        }
    }

    fn assign(&mut self) -> R<E> {
        let t = self.peek();
        let starts = t == "(" || t == "<" && self.rest().trim_start_matches('<').trim_start().starts_with(|c: char| c.is_ascii_uppercase()) && self.rest().split_once('>').is_some_and(|x| x.1.trim_start().starts_with('(')) || t.chars().next().is_some_and(word_char);
        if starts && let Some(f) = self.arrow() {
            return f;
        }
        let left = self.ternary()?;
        for op in ["=", "+=", "-=", "*=", "/="] {
            if self.take(op) {
                return Ok(E::Assign(op, Box::new(left), Box::new(self.expr()?)));
            }
        }
        Ok(left)
    }

    fn ternary(&mut self) -> R<E> {
        let c = self.binary(0)?;
        if !self.take("?") {
            return Ok(c);
        }
        let a = self.expr()?;
        self.need(":")?;
        let b = self.expr()?;
        Ok(E::Cond(Box::new(c), Box::new(a), Box::new(b)))
    }

    fn binary(&mut self, level: usize) -> R<E> {
        if level == BINARY.len() {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        loop {
            let t = self.peek();
            let Some(op) = BINARY[level].iter().find(|o| **o == t).copied() else { return Ok(left) };
            if self.rest()[t.len()..].starts_with('=') && matches!(op, "+" | "-" | "*" | "/") {
                return Ok(left);
            }
            self.at += t.len();
            let right = self.binary(level + 1)?;
            left = E::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn unary(&mut self) -> R<E> {
        let t = self.peek();
        for op in ["!", "-", "+", "typeof", "await", "void", "++", "--"] {
            if t == op {
                self.at += t.len();
                return Ok(E::Unary(op, Box::new(self.unary()?)));
            }
        }
        self.postfix()
    }

    fn postfix(&mut self) -> R<E> {
        let mut e = self.primary()?;
        loop {
            let line = self.line();
            let t = self.peek();
            match t {
                "." | "?." => {
                    self.at += t.len();
                    e = match self.peek() {
                        "(" => continue,
                        "[" => continue,
                        _ => E::Member(Box::new(e), self.word()?, line),
                    };
                }
                "[" => {
                    self.at += 1;
                    let i = self.expr()?;
                    self.need("]")?;
                    e = E::Index(Box::new(e), Box::new(i));
                }
                "(" => {
                    self.at += 1;
                    let mut args = vec![];
                    while !self.take(")") {
                        args.push(self.item()?);
                        if !self.take(",") {
                            self.need(")")?;
                            break;
                        }
                    }
                    e = E::Call(Box::new(e), args, line);
                }
                "<" if self.generic_call() => self.generics(),
                "!" if !self.rest()[1..].starts_with('=') => self.at += 1,
                "as" | "satisfies" => {
                    self.at += t.len();
                    if !self.take("const") {
                        self.skip_type();
                    }
                }
                "++" | "--" => {
                    self.at += 2;
                    e = E::Assign(if t == "++" { "+=" } else { "-=" }, Box::new(e), Box::new(E::Num(1.0)));
                }
                _ => return Ok(e),
            }
        }
    }

    fn generic_call(&mut self) -> bool {
        let r = self.rest();
        !r[1..].starts_with([' ', '=']) && r.find(">(").is_some_and(|k| k < 120 && !r[1..k].contains([';', '=', '&', '?', '+']))
    }

    fn item(&mut self) -> R<E> {
        if self.take("...") { Ok(E::Spread(Box::new(self.expr()?))) } else { self.expr() }
    }

    fn primary(&mut self) -> R<E> {
        let line = self.line();
        let t = self.peek();
        let Some(c) = t.chars().next() else { return self.fail("the code ends in the middle") };
        if c.is_ascii_digit() || c == '.' && self.rest()[1..].starts_with(|c: char| c.is_ascii_digit()) {
            let r = self.rest();
            let mut n = r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')).unwrap_or(r.len());
            if r[..n].ends_with(['e', 'E']) && !r.starts_with("0x") && r[n..].starts_with(['+', '-']) {
                n += 1 + r[n + 1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len() - n - 1);
            }
            let text = r[..n].replace('_', "");
            self.at += n;
            let v = match text.strip_prefix("0x") {
                Some(h) => u64::from_str_radix(h, 16).ok().map(|v| v as f64),
                None => text.parse().ok(),
            };
            return v.map_or_else(|| self.fail("a number can't be read"), |v| Ok(E::Num(v)));
        }
        match t {
            "\"" | "'" => return Ok(E::Str(self.string()?)),
            "`" => return self.template(),
            "(" => {
                self.at += 1;
                let mut e = self.expr()?;
                while self.take(",") {
                    e = self.expr()?;
                }
                self.need(")")?;
                return Ok(e);
            }
            "[" => {
                self.at += 1;
                let mut all = vec![];
                while !self.take("]") {
                    if self.take(",") {
                        all.push(E::Undefined);
                        continue;
                    }
                    all.push(self.item()?);
                    if !self.take(",") {
                        self.need("]")?;
                        break;
                    }
                }
                return Ok(E::Array(all));
            }
            "{" => return self.object(),
            "<" => return self.element(),
            "/" => {
                self.at += 1;
                let mut class = false;
                let mut chars = self.rest().chars();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '[' => class = true,
                        ']' => class = false,
                        '/' if !class => break,
                        _ => {}
                    }
                }
                self.at = self.src.len() - chars.as_str().len();
                let n = self.rest().find(|c| !word_char(c)).unwrap_or(0);
                self.at += n;
                return Ok(E::New(line));
            }
            _ => {}
        }
        let w = self.word()?;
        Ok(match w.as_str() {
            "true" => E::Bool(true),
            "false" => E::Bool(false),
            "null" => E::Null,
            "undefined" => E::Undefined,
            "function" => E::Func(Rc::new(self.function()?.1)),
            "new" if self.peek() == "Array" => E::Ident(self.word()?, line),
            "new" => {
                let _ = self.postfix()?;
                E::New(line)
            }
            _ => E::Ident(w, line),
        })
    }

    fn template(&mut self) -> R<E> {
        self.at += 1;
        let mut parts = vec![];
        let mut text = String::new();
        loop {
            let r = self.rest();
            let Some(c) = r.chars().next() else { return self.fail("a template string does not end") };
            if r.starts_with("${") {
                self.at += 2;
                parts.push(E::Str(std::mem::take(&mut text)));
                parts.push(self.expr()?);
                self.need("}")?;
                continue;
            }
            self.at += c.len_utf8();
            match c {
                '`' => break,
                '\\' => {
                    let mut chars = self.rest().chars();
                    text.extend(escaped(&mut chars));
                    self.at = self.src.len() - chars.as_str().len();
                }
                c => text.push(c),
            }
        }
        parts.push(E::Str(text));
        Ok(E::Template(parts))
    }

    fn object(&mut self) -> R<E> {
        self.at += 1;
        let mut all = vec![];
        while !self.take("}") {
            if self.take("...") {
                all.push((Key::Spread, self.expr()?));
            } else if self.take("[") {
                let k = self.expr()?;
                self.need("]")?;
                self.need(":")?;
                all.push((Key::Computed(k), self.expr()?));
            } else {
                let line = self.line();
                let t = self.peek();
                let name = if matches!(t, "\"" | "'") {
                    self.string()?
                } else if t.starts_with(|c: char| c.is_ascii_digit()) {
                    self.at += t.len();
                    t.to_string()
                } else {
                    self.word()?
                };
                let v = if self.take(":") {
                    self.expr()?
                } else if self.peek() == "(" {
                    let params = self.params()?;
                    if self.take(":") {
                        self.skip_type();
                    }
                    E::Func(Rc::new(Func { params, body: self.block()? }))
                } else {
                    E::Ident(name.clone(), line)
                };
                all.push((Key::Name(name), v));
            }
            if !self.take(",") {
                self.need("}")?;
                break;
            }
        }
        Ok(E::Object(all))
    }

    fn tag_name(&mut self) -> String {
        self.space();
        let r = self.rest();
        let n = r.find(|c: char| !(word_char(c) || matches!(c, '.' | '-' | ':'))).unwrap_or(r.len());
        self.at += n;
        r[..n].to_string()
    }

    fn element(&mut self) -> R<E> {
        let line = self.line();
        self.need("<")?;
        let tag = self.tag_name();
        let mut attrs = vec![];
        loop {
            if self.take("/") {
                self.need(">")?;
                return Ok(E::Jsx(Box::new(Jsx { tag, attrs, kids: vec![], line })));
            }
            self.space();
            if self.rest().starts_with('>') {
                self.at += 1;
                break;
            }
            if self.take("{") {
                self.need("...")?;
                let e = self.expr()?;
                self.need("}")?;
                attrs.push(("...".to_string(), e));
                continue;
            }
            let name = self.tag_name();
            if name.is_empty() {
                return self.fail("an attribute can't be read");
            }
            let value = if self.take("=") {
                self.space();
                let r = self.rest();
                if r.starts_with(['"', '\'']) {
                    let q = &r[..1];
                    let end = r[1..].find(q).map_or(r.len() - 1, |k| k + 1);
                    self.at += end + 1;
                    E::Str(entities(&r[1..end]))
                } else {
                    self.need("{")?;
                    let e = self.expr()?;
                    self.need("}")?;
                    e
                }
            } else {
                E::Bool(true)
            };
            attrs.push((name, value));
        }
        let mut kids = vec![];
        loop {
            let r = self.rest();
            if r.is_empty() {
                return self.fail(&format!("<{tag}> is not closed"));
            }
            if r.starts_with("</") {
                self.at += 2;
                self.tag_name();
                self.need(">")?;
                return Ok(E::Jsx(Box::new(Jsx { tag, attrs, kids, line })));
            }
            if r.starts_with('<') {
                kids.push(self.element()?);
            } else if r.starts_with('{') {
                self.at += 1;
                if !self.take("}") {
                    kids.push(self.item()?);
                    self.need("}")?;
                }
            } else {
                let n = r.find(['<', '{']).unwrap_or(r.len());
                self.at += n;
                let text = squeezed(&r[..n]);
                if !text.is_empty() {
                    kids.push(E::Str(entities(&text)));
                }
            }
        }
    }
}

fn escaped(chars: &mut std::str::Chars) -> Option<char> {
    match chars.next()? {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => None,
        'u' => {
            let braced = chars.as_str().starts_with('{');
            if braced {
                chars.next();
            }
            let hex: String = chars.by_ref().take(if braced { 8 } else { 4 }).take_while(|c| *c != '}').collect();
            u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
        }
        c => Some(c),
    }
}

fn squeezed(raw: &str) -> String {
    let lines: Vec<&str> = raw.split('\n').collect();
    let n = lines.len();
    let kept: Vec<&str> = lines.iter().enumerate().map(|(i, l)| {
        let l = if i > 0 { l.trim_start() } else { l };
        if i + 1 < n { l.trim_end() } else { l }
    }).filter(|l| !l.is_empty()).collect();
    kept.join(" ")
}

fn entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let named = [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&nbsp;", "\u{a0}"), ("&rarr;", "→"), ("&larr;", "←"), ("&middot;", "·"), ("&mdash;", "—"), ("&ndash;", "–"), ("&hellip;", "…"), ("&copy;", "©"), ("&times;", "×")];
    named.iter().fold(s.to_string(), |t, (a, b)| t.replace(a, b))
}

pub fn parse(src: &str) -> Result<Module, String> {
    let mut p = P { src, at: 0, deep: 0 };
    let mut m = Module::default();
    loop {
        let t = p.peek();
        match t {
            "" => return Ok(m),
            "import" => {
                p.at += 6;
                if p.take("type") && p.peek() != "from" {
                    let end = p.rest().find(['"', '\'']).unwrap_or(0);
                    p.at += end;
                    p.string()?;
                    p.take(";");
                    continue;
                }
                let mut names: Vec<(String, String)> = vec![];
                while !matches!(p.peek(), "\"" | "'") {
                    if p.take("{") {
                        while !p.take("}") {
                            p.take("type");
                            let real = p.word()?;
                            let local = if p.take("as") { p.word()? } else { real.clone() };
                            names.push((local, real));
                            p.take(",");
                        }
                    } else if p.take("*") {
                        p.need("as")?;
                        names.push((p.word()?, "*".into()));
                    } else if !p.take(",") && !p.take("from") {
                        names.push((p.word()?, "default".into()));
                    }
                }
                let from = p.string()?;
                p.take(";");
                if names.is_empty() {
                    names.push((String::new(), String::new()));
                }
                m.imports.extend(names.into_iter().map(|(local, real)| (local, real, from.clone())));
            }
            "export" => {
                p.at += 6;
                if p.take("default") {
                    if !matches!(p.peek(), "function" | "const") {
                        let v = p.expr()?;
                        p.take(";");
                        m.values.push(("default".into(), Rc::new(v)));
                    } else {
                        p.take("function");
                        let (name, f) = p.function()?;
                        let f = Rc::new(E::Func(Rc::new(f)));
                        if let Some(n) = name {
                            m.values.push((n, f.clone()));
                        }
                        m.values.push(("default".into(), f));
                    }
                } else if matches!(p.peek(), "{" | "*") {
                    let mut names = vec![];
                    if p.take("{") {
                        while !p.take("}") {
                            p.take("type");
                            let real = p.word()?;
                            let local = if p.take("as") { p.word()? } else { real.clone() };
                            names.push((local, real));
                            p.take(",");
                        }
                    } else {
                        p.need("*")?;
                        names.push(("*".into(), "*".into()));
                    }
                    if p.take("from") {
                        let from = p.string()?;
                        m.imports.extend(names.into_iter().map(|(local, real)| (local, real, from.clone())));
                    }
                    p.take(";");
                }
            }
            "type" | "interface" | "declare" => {
                p.take("declare");
                p.declaration();
            }
            "enum" => {
                p.at += 4;
                p.word()?;
                p.balanced();
            }
            "async" => p.at += 5,
            _ => {
                for s in p.statement()? {
                    if let S::Let(pat, value) = s {
                        match pat {
                            Pat::Name(n) => m.values.push((n, Rc::new(value))),
                            Pat::Object(all, _) => {
                                let whole = Rc::new(value);
                                let hidden = format!("\u{1}{}", m.values.len());
                                m.values.push((hidden.clone(), whole));
                                for (key, pat) in all {
                                    if let Pat::Name(n) = pat {
                                        m.values.push((n, Rc::new(E::Member(Box::new(E::Ident(hidden.clone(), 0)), key, 0))));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}
