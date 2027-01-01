// SPDX-License-Identifier: AGPL-3.0-only
//! Just enough JSON to read the Synapse logs, the history of Volti 1.x and the GitHub answer.

const DEPTH: u32 = 24;

#[derive(Clone, PartialEq, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(text: &str) -> Option<Json> {
        let mut p = Parser { rest: text.trim_start_matches('\u{FEFF}') };
        let value = p.value(DEPTH)?;
        p.space();
        p.rest.is_empty().then_some(value)
    }
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.fields().iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn fields(&self) -> &[(String, Json)] {
        match self {
            Self::Object(fields) => fields,
            _ => &[],
        }
    }
    pub fn list(&self) -> &[Json] {
        match self {
            Self::List(items) => items,
            _ => &[],
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
    }

    fn eat(&mut self, token: &str) -> bool {
        match self.rest.strip_prefix(token) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Items separated by commas until `end`.
    fn items(&mut self, end: &str, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.space();
        if self.eat(end) {
            return Some(());
        }
        loop {
            item(self)?;
            self.space();
            if self.eat(end) {
                return Some(());
            }
            if !self.eat(",") {
                return None;
            }
        }
    }

    fn value(&mut self, depth: u32) -> Option<Json> {
        let depth = depth.checked_sub(1)?;
        self.space();
        if self.eat("[") {
            let mut list = vec![];
            self.items("]", |p| {
                list.push(p.value(depth)?);
                Some(())
            })?;
            return Some(Json::List(list));
        }
        if self.eat("{") {
            let mut fields = vec![];
            self.items("}", |p| {
                p.space();
                let key = p.string()?;
                p.space();
                if !p.eat(":") {
                    return None;
                }
                fields.push((key, p.value(depth)?));
                Some(())
            })?;
            return Some(Json::Object(fields));
        }
        if self.rest.starts_with('"') {
            return self.string().map(Json::Text);
        }
        for (word, value) in
            [("null", Json::Null), ("true", Json::Bool(true)), ("false", Json::Bool(false))]
        {
            if self.eat(word) {
                return Some(value);
            }
        }
        let number = |c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E');
        let end = self.rest.find(|c| !number(c)).unwrap_or(self.rest.len());
        let (text, rest) = self.rest.split_at(end);
        self.rest = rest;
        text.parse().ok().map(Json::Number)
    }

    fn unit(&mut self) -> Option<u32> {
        let digits = self.rest.get(..4)?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.rest = &self.rest[4..];
        u32::from_str_radix(digits, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat("\"") {
            return None;
        }
        let mut out = String::new();
        loop {
            let at = self.rest.find(['"', '\\'])?;
            out.push_str(&self.rest[..at]);
            self.rest = &self.rest[at..];
            if self.eat("\"") {
                return Some(out);
            }
            let mark = self.rest[1..].chars().next()?;
            self.rest = &self.rest[1 + mark.len_utf8()..];
            out.push(match mark {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\u{8}',
                'f' => '\u{C}',
                '"' | '\\' | '/' => mark,
                'u' => {
                    let first = self.unit()?;
                    let pair = (0xD800..0xDC00).contains(&first) && self.eat("\\u");
                    let code = if pair {
                        let second = self.unit()?.checked_sub(0xDC00)?;
                        0x10000 + ((first - 0xD800) << 10) + second
                    } else {
                        first
                    };
                    char::from_u32(code).unwrap_or('\u{FFFD}')
                }
                _ => return None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_programs_write() {
        let text =
            r#" { "a" : [1, -2.5e1, true, null], "b\\c": "x\u0026y \"\u00e9\" \ud83c\udfa7\n" } "#;
        let json = Json::parse(text).unwrap();
        let list = [Json::Number(1.), Json::Number(-25.), Json::Bool(true), Json::Null];
        assert_eq!(json.get("a").unwrap().list(), list);
        assert_eq!(json.get("b\\c").unwrap().text(), Some("x&y \"é\" 🎧\n"));
        assert_eq!(json.get("c"), None);
        assert_eq!(Json::parse("[]"), Some(Json::List(vec![])));
        assert_eq!(Json::parse("\u{FEFF}{}"), Some(Json::Object(vec![])));
    }

    #[test]
    fn refuses_what_is_broken() {
        for text in [
            "",
            "[",
            "[1,]",
            "{\"a\"}",
            "{\"a\":1",
            "\"a",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\u+123\"",
            "[1] 2",
            "nul",
            "-",
            "{1:2}",
            "\"\\",
            "\"\\ud83c\\u0041\"",
        ] {
            assert_eq!(Json::parse(text), None, "{text}");
        }
        let deep = "[".repeat(100_000);
        assert_eq!(Json::parse(&deep), None, "stops instead of exhausting the stack");
    }
}
