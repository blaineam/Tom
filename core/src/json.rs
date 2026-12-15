//! A small JSON value, parser and writer, so blueprints and `#song=` links need no crate.
#[derive(Clone, Debug, PartialEq)]
pub enum J { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }

impl J {
    pub fn get(&self, k: &str) -> Option<&J> { if let J::Obj(o) = self { o.iter().find(|(n, _)| n == k).map(|(_, v)| v) } else { None } }
    pub fn as_str(&self) -> Option<&str> { if let J::Str(s) = self { Some(s) } else { None } }
    pub fn as_f64(&self) -> Option<f64> { if let J::Num(n) = self { Some(*n) } else { None } }
    pub fn as_bool(&self) -> Option<bool> { if let J::Bool(b) = self { Some(*b) } else { None } }
    pub fn as_arr(&self) -> Option<&[J]> { if let J::Arr(a) = self { Some(a) } else { None } }
    pub fn obj(pairs: Vec<(&str, J)>) -> J { J::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
    pub fn s(v: &str) -> J { J::Str(v.to_string()) }

    pub fn to_string(&self) -> String { let mut o = String::new(); self.write(&mut o); o }
    fn write(&self, o: &mut String) {
        match self {
            J::Null => o.push_str("null"),
            J::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
            J::Num(n) => {
                if !n.is_finite() { o.push_str("null") }
                else if n.fract() == 0.0 && n.abs() < 1e21 { o.push_str(&format!("{:.0}", if *n == 0.0 { 0.0 } else { *n })) }
                else { o.push_str(&format!("{}", n)) }
            }
            J::Str(s) => write_str(s, o),
            J::Arr(a) => { o.push('['); for (i, v) in a.iter().enumerate() { if i > 0 { o.push(','); } v.write(o); } o.push(']'); }
            J::Obj(m) => { o.push('{'); for (i, (k, v)) in m.iter().enumerate() { if i > 0 { o.push(','); } write_str(k, o); o.push(':'); v.write(o); } o.push('}'); }
        }
    }
}

fn write_str(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
}

pub fn parse(src: &str) -> Result<J, String> {
    let mut p = P { b: src.as_bytes(), i: 0, src };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() { return Err(format!("JSON: unexpected text at {}", p.i)); }
    Ok(v)
}

struct P<'a> { b: &'a [u8], i: usize, src: &'a str }
impl<'a> P<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') { self.i += 1; } }
    fn err<T>(&self, m: &str) -> Result<T, String> { Err(format!("JSON: {m} at {}", self.i)) }
    fn value(&mut self, depth: u32) -> Result<J, String> {
        if depth > 64 { return self.err("too deep"); }
        self.ws();
        match self.b.get(self.i) {
            None => self.err("unexpected end"),
            Some(b'{') => {
                self.i += 1; let mut m = vec![]; self.ws();
                if self.b.get(self.i) == Some(&b'}') { self.i += 1; return Ok(J::Obj(m)); }
                loop {
                    self.ws();
                    let k = match self.value(depth + 1)? { J::Str(s) => s, _ => return self.err("key must be a string") };
                    self.ws(); if self.b.get(self.i) != Some(&b':') { return self.err("expected ':'"); } self.i += 1;
                    let v = self.value(depth + 1)?;
                    if let Some(slot) = m.iter_mut().find(|(n, _): &&mut (String, J)| *n == k) { slot.1 = v; } else { m.push((k, v)); }
                    self.ws();
                    match self.b.get(self.i) { Some(b',') => self.i += 1, Some(b'}') => { self.i += 1; return Ok(J::Obj(m)); } _ => return self.err("expected ',' or '}'") }
                }
            }
            Some(b'[') => {
                self.i += 1; let mut a = vec![]; self.ws();
                if self.b.get(self.i) == Some(&b']') { self.i += 1; return Ok(J::Arr(a)); }
                loop {
                    a.push(self.value(depth + 1)?); self.ws();
                    match self.b.get(self.i) { Some(b',') => self.i += 1, Some(b']') => { self.i += 1; return Ok(J::Arr(a)); } _ => return self.err("expected ',' or ']'") }
                }
            }
            Some(b'"') => self.string().map(J::Str),
            Some(b't') if self.src[self.i..].starts_with("true") => { self.i += 4; Ok(J::Bool(true)) }
            Some(b'f') if self.src[self.i..].starts_with("false") => { self.i += 5; Ok(J::Bool(false)) }
            Some(b'n') if self.src[self.i..].starts_with("null") => { self.i += 4; Ok(J::Null) }
            Some(c) if *c == b'-' || c.is_ascii_digit() => {
                let st = self.i; self.i += 1;
                while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') { self.i += 1; }
                self.src[st..self.i].parse::<f64>().map(J::Num).or_else(|_| self.err("bad number"))
            }
            _ => self.err("unexpected character"),
        }
    }
    fn hex4(&mut self) -> Result<u32, String> {
        if self.i + 4 > self.b.len() { return self.err("bad \\u escape"); }
        let v = u32::from_str_radix(&self.src[self.i..self.i + 4], 16).or_else(|_| self.err("bad \\u escape"))?; self.i += 4; Ok(v)
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1; let mut out = String::new();
        loop {
            let st = self.i;
            while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' { self.i += 1; }
            out.push_str(&self.src[st..self.i]);
            match self.b.get(self.i) {
                None => return self.err("unterminated string"),
                Some(b'"') => { self.i += 1; return Ok(out); }
                _ => {
                    self.i += 1;
                    let c = *self.b.get(self.i).ok_or_else(|| "JSON: bad escape".to_string())?; self.i += 1;
                    match c {
                        b'n' => out.push('\n'), b't' => out.push('\t'), b'r' => out.push('\r'), b'b' => out.push('\u{8}'), b'f' => out.push('\u{c}'),
                        b'"' | b'\\' | b'/' => out.push(c as char),
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xd800..0xdc00).contains(&cp) && self.src[self.i..].starts_with("\\u") { self.i += 2; let lo = self.hex4()?; cp = 0x10000 + ((cp - 0xd800) << 10) + (lo.wrapping_sub(0xdc00) & 0x3ff); }
                            out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        }
                        _ => return self.err("bad escape"),
                    }
                }
            }
        }
    }
}
