//! Minimal JSON parser with size and depth limits.

use crate::Error;

pub(crate) const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_DEPTH: usize = 64;

/// A parsed JSON value; booleans and fractional numbers are not needed and collapse to `Other`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Null,
    Int(i64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
    Other,
}

impl Value {
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        if let Value::Obj(members) = self {
            members.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }

    pub(crate) fn as_str(&self) -> Option<&str> {
        if let Value::Str(text) = self {
            Some(text)
        } else {
            None
        }
    }
}

fn bad(message: &str) -> Error {
    Error::Json(message.to_string())
}

/// Parses one JSON document, rejecting oversized or too deeply nested input.
pub(crate) fn parse(text: &str) -> Result<Value, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let mut parser = Parser {
        b: text.as_bytes(),
        i: 0,
    };
    parser.ws();
    let value = parser.value(0)?;
    parser.ws();
    if parser.i != parser.b.len() {
        return Err(bad("trailing data after the document"));
    }
    Ok(value)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.i += 1;
        }
    }

    fn eat(&mut self, expected: u8) -> Result<(), Error> {
        if self.peek() == Some(expected) {
            self.i += 1;
            Ok(())
        } else {
            Err(bad("unexpected character"))
        }
    }

    fn word(&mut self, word: &str, value: Value) -> Result<Value, Error> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(value)
        } else {
            Err(bad("invalid literal"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return Err(bad("nesting too deep"));
        }
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(Value::Str),
            Some(b't') => self.word("true", Value::Other),
            Some(b'f') => self.word("false", Value::Other),
            Some(b'n') => self.word("null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(bad("unexpected character")),
        }
    }

    fn number(&mut self) -> Result<Value, Error> {
        let start = self.i;
        while matches!(
            self.peek(),
            Some(b'+' | b'-' | b'.' | b'e' | b'E' | b'0'..=b'9')
        ) {
            self.i += 1;
        }
        let text = String::from_utf8_lossy(&self.b[start..self.i]);
        if let Ok(number) = text.parse::<i64>() {
            return Ok(Value::Int(number));
        }
        match text.parse::<f64>() {
            Ok(_) => Ok(Value::Other),
            Err(_) => Err(bad("invalid number")),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, Error> {
        self.i += 1;
        self.ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Value::Arr(items));
        }
        loop {
            self.ws();
            items.push(self.value(depth + 1)?);
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(Value::Arr(items));
                }
                _ => return Err(bad("expected , or ] in array")),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, Error> {
        self.i += 1;
        self.ws();
        let mut members = Vec::new();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Value::Obj(members));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            self.eat(b':')?;
            self.ws();
            members.push((key, self.value(depth + 1)?));
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Obj(members));
                }
                _ => return Err(bad("expected , or } in object")),
            }
        }
    }

    fn string(&mut self) -> Result<String, Error> {
        self.eat(b'"')?;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(bad("unterminated string"));
            };
            self.i += 1;
            match byte {
                b'"' => return Ok(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => self.escape(&mut out)?,
                0..=0x1f => return Err(bad("control character in string")),
                _ => out.push(byte),
            }
        }
    }

    fn escape(&mut self, out: &mut Vec<u8>) -> Result<(), Error> {
        let Some(kind) = self.peek() else {
            return Err(bad("bad escape"));
        };
        self.i += 1;
        let decoded = match kind {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => self.unicode()?,
            _ => return Err(bad("bad escape")),
        };
        let mut buffer = [0u8; 4];
        out.extend_from_slice(decoded.encode_utf8(&mut buffer).as_bytes());
        Ok(())
    }

    fn hex4(&mut self) -> Result<u32, Error> {
        let end = self.i + 4;
        let Some(slice) = self.b.get(self.i..end) else {
            return Err(bad("bad unicode escape"));
        };
        let digits = String::from_utf8_lossy(slice);
        match u32::from_str_radix(&digits, 16) {
            Ok(number) => {
                self.i = end;
                Ok(number)
            }
            Err(_) => Err(bad("bad unicode escape")),
        }
    }

    fn unicode(&mut self) -> Result<char, Error> {
        let high = self.hex4()?;
        if (0xD800..0xDC00).contains(&high) && self.b[self.i..].starts_with(b"\\u") {
            let saved = self.i;
            self.i += 2;
            let low = self.hex4()?;
            if (0xDC00..0xE000).contains(&low) {
                let code = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
                return Ok(char::from_u32(code).unwrap_or('\u{FFFD}'));
            }
            self.i = saved;
        }
        Ok(char::from_u32(high).unwrap_or('\u{FFFD}'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalars_and_containers() {
        let value = parse(r#" {"a":[1,-2,3.5,true,false,null],"b":{"c":"d"}} "#).unwrap();
        let list = value.get("a").unwrap();
        assert!(matches!(list, Value::Arr(items) if items.len() == 6));
        if let Value::Arr(items) = list {
            assert_eq!(items[0], Value::Int(1));
            assert_eq!(items[1], Value::Int(-2));
            assert_eq!(items[2], Value::Other);
            assert_eq!(items[5], Value::Null);
        }
        let inner = value.get("b").unwrap().get("c").unwrap();
        assert_eq!(inner.as_str(), Some("d"));
        assert_eq!(value.get("zzz"), None);
        assert_eq!(Value::Null.get("a"), None);
        assert_eq!(Value::Null.as_str(), None);
        assert_eq!(parse("[]").unwrap(), Value::Arr(Vec::new()));
        assert_eq!(parse("{}").unwrap(), Value::Obj(Vec::new()));
    }

    #[test]
    fn decodes_escapes_and_surrogates() {
        let text = r#"{"a":"x\ny\u00e9\ud83d\ude00\ud800q\/\b\f\r\t\\\""}"#;
        let value = parse(text).unwrap();
        let decoded = value.get("a").unwrap().as_str().unwrap();
        assert_eq!(decoded, "x\ny\u{e9}\u{1f600}\u{fffd}q/\u{8}\u{c}\r\t\\\"");
        let pair = parse(r#""\ud800\u0041""#).unwrap();
        assert_eq!(pair.as_str(), Some("\u{fffd}A"));
    }

    #[test]
    fn rejects_malformed_documents() {
        let cases = [
            "",
            "{",
            "[1,",
            "{\"a\" 1}",
            "{\"a\":1,}",
            "[1 2]",
            "tru",
            "-",
            "\"abc",
            "\"\\q\"",
            "\"\\u12\"",
            "\"\\",
            "[1] x",
            "{1:2}",
            "\"a\nb\"",
            "1+2",
        ];
        for text in cases {
            assert!(matches!(parse(text), Err(Error::Json(_))), "case {text:?}");
        }
    }

    #[test]
    fn enforces_depth_and_size_limits() {
        let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
        assert!(matches!(parse(&deep), Err(Error::Json(_))));
        let fine = format!("{}{}", "[".repeat(10), "]".repeat(10));
        assert!(parse(&fine).is_ok());
        let huge = "a".repeat(MAX_BYTES + 1);
        assert_eq!(parse(&huge), Err(Error::TooLarge));
    }
}
