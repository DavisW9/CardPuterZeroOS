//! A small JSON reader for input we don't trust, such as M5's app
//! registry. The engine that reads it runs as root and a panic aborts it,
//! so it is bounded: input past `MAX_INPUT` and nesting past `MAX_DEPTH`
//! are errors, and nothing indexes past the end.

/// The registry is about 1.2 MB.
pub const MAX_INPUT: usize = 16 << 20;
/// The registry nests five deep.
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// The number's text, so an integer reads apart from a float.
    Num(String),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// The value at `key`. A key given twice reads as its last, as
    /// Python's json does.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(kv) => kv.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// An integer, written without a fraction or exponent.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Num(n) if !n.contains(['.', 'e', 'E']) => n.parse().ok(),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> &[Value] {
        match self {
            Value::Arr(a) => a,
            _ => &[],
        }
    }

    pub fn is_obj(&self) -> bool {
        matches!(self, Value::Obj(_))
    }

    /// The string at `key`, or none.
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str()
    }

    /// Python's truth: false, null, 0, "" and empty collections are false.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Num(n) => n.parse::<f64>().is_ok_and(|f| f != 0.0),
            Value::Str(s) => !s.is_empty(),
            Value::Arr(a) => !a.is_empty(),
            Value::Obj(o) => !o.is_empty(),
        }
    }
}

/// Parses one JSON value, and nothing after it but space.
pub fn parse(text: &[u8]) -> Option<Value> {
    if text.len() > MAX_INPUT {
        return None;
    }
    let mut p = Parser { s: text, i: 0 };
    let v = p.value(0)?;
    p.ws();
    (p.i == p.s.len()).then_some(v)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|b| b.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }

    fn word(&mut self, w: &[u8]) -> Option<()> {
        let end = self.i.checked_add(w.len())?;
        (self.s.get(self.i..end)? == w).then(|| self.i = end)
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        match self.peek()? {
            b'{' => {
                self.i += 1;
                let mut kv = Vec::new();
                if self.peek()? == b'}' {
                    self.i += 1;
                    return Some(Value::Obj(kv));
                }
                loop {
                    self.ws();
                    let k = string(self.s, &mut self.i)?;
                    if self.peek()? != b':' {
                        return None;
                    }
                    self.i += 1;
                    kv.push((k, self.value(depth + 1)?));
                    match self.peek()? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(Value::Obj(kv));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                if self.peek()? == b']' {
                    self.i += 1;
                    return Some(Value::Arr(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    match self.peek()? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(Value::Arr(a));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => string(self.s, &mut self.i).map(Value::Str),
            b't' => self.word(b"true").map(|_| Value::Bool(true)),
            b'f' => self.word(b"false").map(|_| Value::Bool(false)),
            b'n' => self.word(b"null").map(|_| Value::Null),
            _ => {
                let start = self.i;
                while self
                    .s
                    .get(self.i)
                    .is_some_and(|b| matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
                {
                    self.i += 1;
                }
                let t = std::str::from_utf8(self.s.get(start..self.i)?).ok()?;
                t.parse::<f64>().ok()?;
                Some(Value::Num(t.to_string()))
            }
        }
    }
}

/// The string that starts at `s[*i]`, a `"`, unescaped; `*i` moves past
/// its closing quote. Shared with the config reader.
pub(crate) fn string(s: &[u8], i: &mut usize) -> Option<String> {
    if s.get(*i) != Some(&b'"') {
        return None;
    }
    *i += 1;
    let mut out = Vec::new();
    while let Some(&b) = s.get(*i) {
        *i += 1;
        match b {
            b'"' => return String::from_utf8(out).ok(),
            b'\\' => {
                let e = *s.get(*i)?;
                *i += 1;
                match e {
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    b'r' => out.push(b'\r'),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'u' => {
                        let mut cp = hex4(s, *i)?;
                        *i += 4;
                        if (0xd800..0xdc00).contains(&cp)
                            && s.get(*i..*i + 2) == Some(b"\\u")
                            && let Some(lo) = hex4(s, *i + 2)
                            && (0xdc00..0xe000).contains(&lo)
                        {
                            *i += 6;
                            cp = 0x10000 + ((cp - 0xd800) << 10) + (lo - 0xdc00);
                        }
                        let ch = char::from_u32(cp).unwrap_or('\u{fffd}');
                        out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                    }
                    other => out.push(other),
                }
            }
            _ => out.push(b),
        }
    }
    None
}

fn hex4(s: &[u8], at: usize) -> Option<u32> {
    let h = std::str::from_utf8(s.get(at..at.checked_add(4)?)?).ok()?;
    u32::from_str_radix(h, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_values_and_escapes() {
        let v = parse(
            br#" {"a": [1, -2.5e1, true, null], "s": "q\"\u00e9\ud83d\ude00", "o": {}, "a": [7]} "#,
        )
        .unwrap();
        assert_eq!(v.get("a").unwrap().as_arr(), [Value::Num("7".into())]);
        assert_eq!(v.str("s"), Some("q\"\u{e9}\u{1f600}"));
        assert_eq!(v.get("o"), Some(&Value::Obj(vec![])));
        let n = parse(b"[1000, 1000.0, 1e3, -2]").unwrap();
        let ints: Vec<_> = n.as_arr().iter().map(Value::as_int).collect();
        assert_eq!(ints, [Some(1000), None, None, Some(-2)]);
    }

    #[test]
    fn truth_is_pythons() {
        for (t, want) in [
            ("true", true),
            ("1", true),
            ("\"x\"", true),
            ("false", false),
            ("0", false),
            ("\"\"", false),
            ("null", false),
            ("[]", false),
        ] {
            assert_eq!(parse(t.as_bytes()).unwrap().truthy(), want, "{t}");
        }
    }

    #[test]
    fn broken_or_too_deep_input_is_none() {
        for bad in [
            &b"{"[..],
            b"[1,]",
            b"{\"a\" 1}",
            b"\"open",
            b"\"\\u12",
            b"tru",
            b"1 2",
            b"-",
            b"",
        ] {
            assert_eq!(parse(bad), None, "{:?}", String::from_utf8_lossy(bad));
        }
        let deep = "[".repeat(MAX_DEPTH + 2) + &"]".repeat(MAX_DEPTH + 2);
        assert_eq!(parse(deep.as_bytes()), None);
        let ok = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
        assert!(parse(ok.as_bytes()).is_some());
    }

    #[test]
    fn mangled_input_never_panics() {
        let base = include_bytes!("../../../os/store/testdata/registry.json");
        let mut seed = 0x9e37_79b9u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for _ in 0..2000 {
            let mut m = base.to_vec();
            for _ in 0..(next() % 6) {
                let i = next() as usize % m.len();
                m[i] = (next() >> 8) as u8;
            }
            let cut = next() as usize % m.len() + 1;
            m.truncate(cut);
            let _ = parse(&m);
        }
        assert!(parse(base).is_some());
    }
}
