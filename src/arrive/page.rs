pub enum Node {
    El(El),
    Text(String),
}

#[derive(Default)]
pub struct El {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}

const VOID: [&str; 12] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track"];
const RAW: [&str; 4] = ["script", "style", "textarea", "title"];

impl El {
    pub fn is(&self, tag: &str) -> bool {
        self.tag.eq_ignore_ascii_case(tag)
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map(|a| a.1.as_str())
    }

    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        match self.attrs.iter_mut().find(|a| a.0.eq_ignore_ascii_case(name)) {
            Some(a) => a.1 = value.into(),
            None => self.attrs.push((name.into(), value.into())),
        }
    }

    pub fn drop_attr(&mut self, name: &str) {
        self.attrs.retain(|a| !a.0.eq_ignore_ascii_case(name));
    }

    pub fn text(&self) -> String {
        self.kids.iter().map(|k| match k {
            Node::Text(t) => t.clone(),
            Node::El(e) => e.text(),
        }).collect()
    }

    pub fn find<'a>(&'a self, ok: &dyn Fn(&El) -> bool) -> Option<&'a El> {
        if ok(self) {
            return Some(self);
        }
        find(&self.kids, ok)
    }
}

pub fn find<'a>(all: &'a [Node], ok: &dyn Fn(&El) -> bool) -> Option<&'a El> {
    all.iter().find_map(|n| match n {
        Node::El(e) => e.find(ok),
        Node::Text(_) => None,
    })
}

pub fn each<'a>(all: &'a [Node], f: &mut dyn FnMut(&'a El)) {
    for n in all {
        if let Node::El(e) = n {
            f(e);
            each(&e.kids, f);
        }
    }
}

fn shut(stack: &mut Vec<El>) {
    if stack.len() > 1
        && let Some(done) = stack.pop()
        && let Some(up) = stack.last_mut()
    {
        up.kids.push(Node::El(done));
    }
}

const DEEPEST: usize = 200;

fn closing(rest: &str, tag: &str) -> usize {
    rest.match_indices("</").find(|(k, _)| rest.as_bytes().get(k + 2..k + 2 + tag.len()).is_some_and(|n| n.eq_ignore_ascii_case(tag.as_bytes()))).map_or(rest.len(), |x| x.0)
}

pub fn parse(src: &str) -> Result<Vec<Node>, String> {
    let mut stack = vec![El::default()];
    let mut rest = src;
    let put = |stack: &mut Vec<El>, n: Node| {
        if let Some(up) = stack.last_mut() {
            up.kids.push(n);
        }
    };
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.split_once("-->").map_or("", |x| x.1);
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            rest = rest.split_once('>').map_or("", |x| x.1);
        } else if let Some(after) = rest.strip_prefix("</") {
            let (name, tail) = after.split_once('>').unwrap_or((after, ""));
            rest = tail;
            if let Some(k) = stack.iter().rposition(|e| e.tag.eq_ignore_ascii_case(name.trim())).filter(|k| *k > 0) {
                while stack.len() > k {
                    shut(&mut stack);
                }
            }
        } else if rest.len() > 1 && rest.starts_with('<') && rest.as_bytes()[1].is_ascii_alphabetic() {
            let (el, closed, tail) = tag(&rest[1..]);
            rest = tail;
            if RAW.iter().any(|t| el.is(t)) && !closed {
                let at = closing(rest, &el.tag);
                let mut el = el;
                el.kids.push(Node::Text(rest[..at].to_string()));
                rest = rest[at..].split_once('>').map_or("", |x| x.1);
                put(&mut stack, Node::El(el));
            } else if closed || VOID.iter().any(|t| el.is(t)) {
                put(&mut stack, Node::El(el));
            } else if stack.len() > DEEPEST {
                return Err(format!("elements are nested more than {DEEPEST} deep"));
            } else {
                stack.push(el);
            }
        } else {
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let at = rest[first..].find('<').map_or(rest.len(), |k| k + first);
            put(&mut stack, Node::Text(rest[..at].to_string()));
            rest = &rest[at..];
        }
    }
    while stack.len() > 1 {
        shut(&mut stack);
    }
    Ok(stack.pop().map(|e| e.kids).unwrap_or_default())
}

fn tag(src: &str) -> (El, bool, &str) {
    let b = src.as_bytes();
    let space = |c: u8| c.is_ascii_whitespace();
    let mut i = 0;
    while i < b.len() && !space(b[i]) && b[i] != b'>' && b[i] != b'/' {
        i += 1;
    }
    let mut el = El { tag: src[..i].to_string(), ..El::default() };
    let mut closed = false;
    loop {
        while i < b.len() && (space(b[i]) || b[i] == b'/') {
            closed = b[i] == b'/';
            i += 1;
        }
        if i >= b.len() {
            return (el, closed, "");
        }
        if b[i] == b'>' {
            return (el, closed, &src[i + 1..]);
        }
        closed = false;
        let from = i;
        i += 1;
        while i < b.len() && !space(b[i]) && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = src[from..i].to_string();
        while i < b.len() && space(b[i]) {
            i += 1;
        }
        let mut value = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && space(b[i]) {
                i += 1;
            }
            if i < b.len() && matches!(b[i], b'"' | b'\'') {
                let q = b[i];
                let from = i + 1;
                i = from;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                value = src[from..i].to_string();
                i = (i + 1).min(b.len());
            } else {
                let from = i;
                while i < b.len() && !space(b[i]) && b[i] != b'>' {
                    i += 1;
                }
                value = src[from..i].to_string();
            }
        }
        el.attrs.push((name, value));
    }
}

pub fn write(all: &[Node], out: &mut String) {
    for n in all {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::El(e) => {
                out.push('<');
                out.push_str(&e.tag);
                for (k, v) in &e.attrs {
                    out.push(' ');
                    out.push_str(k);
                    out.push_str("=\"");
                    out.push_str(&v.replace('"', "&quot;"));
                    out.push('"');
                }
                out.push('>');
                if !VOID.iter().any(|t| e.is(t)) {
                    write(&e.kids, out);
                    out.push_str("</");
                    out.push_str(&e.tag);
                    out.push('>');
                }
            }
        }
    }
}
