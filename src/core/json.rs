//! A small strict JSON (RFC 8259) reader, enough for the Wynncraft API's answers.

/// Containers may nest this deep. The parser recurses, so unbounded input could overflow the
/// stack.
const MAX_DEPTH: usize = 64;

/// A parsed JSON value. Object members keep the document's order.
#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// The members of an object, in document order.
    pub fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        match self {
            Self::Object(members) => Some(members),
            _ => None,
        }
    }

    /// The member called `key`, if this is an object that has one. The last one wins when a key
    /// is repeated, as in most JSON readers.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        self.as_object()?
            .iter()
            .rev()
            .find_map(|(name, value)| (name == key).then_some(value))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }

    /// The number as an integer; `None` if it has a fractional part or doesn't fit.
    pub fn as_i64(&self) -> Option<i64> {
        // -2^63 is exact as an `f64`, and `i64::MAX` isn't: the upper bound is 2^63, excluded.
        const LIMIT: f64 = 9_223_372_036_854_775_808.0;
        self.as_f64()
            .filter(|number| number.fract() == 0.0 && (-LIMIT..LIMIT).contains(number))
            .map(|number| number as i64)
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(values) => Some(values),
            _ => None,
        }
    }
}

/// Parses a whole JSON document. Errors name the byte offset they were found at.
pub fn parse(input: &str) -> Result<JsonValue, String> {
    let mut parser = Parser { input, pos: 0 };
    let value = parser.value(0)?;
    parser.skip_whitespace();
    if parser.pos < input.len() {
        return Err(parser.error("unexpected text after the document"));
    }
    Ok(value)
}

struct Parser<'a> {
    input: &'a str,
    /// Always on a character boundary.
    pos: usize,
}

impl Parser<'_> {
    fn error(&self, message: &str) -> String {
        format!("{message} at byte {}", self.pos)
    }

    fn peek(&self) -> Option<u8> {
        self.input.as_bytes().get(self.pos).copied()
    }

    /// Consumes `byte` (ASCII) if it is next.
    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.pos += 1;
        }
        found
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    /// Parses the value after any whitespace, inside `depth` containers.
    fn value(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{' | b'[') if depth >= MAX_DEPTH => Err(self.error("too deeply nested")),
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => self.string().map(JsonValue::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.literal("false", JsonValue::Bool(false)),
            Some(b'n') => self.literal("null", JsonValue::Null),
            Some(_) => Err(self.error("expected a value")),
            None => Err(self.error("unexpected end of input")),
        }
    }

    fn literal(&mut self, word: &str, value: JsonValue) -> Result<JsonValue, String> {
        if !self.input.as_bytes()[self.pos..].starts_with(word.as_bytes()) {
            return Err(self.error("expected a value"));
        }
        self.pos += word.len();
        Ok(value)
    }

    fn object(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.pos += 1;
        let mut members = Vec::new();
        self.skip_whitespace();
        if self.eat(b'}') {
            return Ok(JsonValue::Object(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.error("expected a member name"));
            }
            let name = self.string()?;
            self.skip_whitespace();
            if !self.eat(b':') {
                return Err(self.error("expected ':'"));
            }
            members.push((name, self.value(depth)?));
            self.skip_whitespace();
            if self.eat(b'}') {
                return Ok(JsonValue::Object(members));
            }
            if !self.eat(b',') {
                return Err(self.error("expected ',' or '}'"));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.pos += 1;
        let mut values = Vec::new();
        self.skip_whitespace();
        if self.eat(b']') {
            return Ok(JsonValue::Array(values));
        }
        loop {
            values.push(self.value(depth)?);
            self.skip_whitespace();
            if self.eat(b']') {
                return Ok(JsonValue::Array(values));
            }
            if !self.eat(b',') {
                return Err(self.error("expected ',' or ']'"));
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            // Only ASCII bytes end a run, so its ends are character boundaries.
            let start = self.pos;
            while !matches!(self.peek(), None | Some(b'"' | b'\\' | 0..=0x1F)) {
                self.pos += 1;
            }
            out.push_str(&self.input[start..self.pos]);
            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => out.push(self.escape()?),
                Some(_) => return Err(self.error("unescaped control character")),
                None => return Err(self.error("unterminated string")),
            }
        }
    }

    /// Parses an escape sequence, from its backslash.
    fn escape(&mut self) -> Result<char, String> {
        let unescaped = match self.input.as_bytes().get(self.pos + 1) {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{C}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => return self.unicode_escape(),
            _ => return Err(self.error("invalid escape")),
        };
        self.pos += 2;
        Ok(unescaped)
    }

    /// Parses `\uXXXX`, or the two of them that make a surrogate pair.
    fn unicode_escape(&mut self) -> Result<char, String> {
        let first = self.utf16_unit()?;
        let code = match first {
            0xD800..=0xDBFF => {
                let second = self.utf16_unit()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(self.error("unpaired surrogate before this"));
                }
                0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00)
            }
            _ => first,
        };
        // Only a low surrogate on its own is left to refuse.
        char::from_u32(code).ok_or_else(|| self.error("unpaired surrogate before this"))
    }

    /// Parses one `\uXXXX`.
    fn utf16_unit(&mut self) -> Result<u32, String> {
        let digits = self.input.as_bytes()[self.pos..]
            .strip_prefix(b"\\u")
            .and_then(|rest| rest.first_chunk::<4>())
            .ok_or_else(|| self.error("expected \\uXXXX"))?;
        let mut unit = 0;
        for &digit in digits {
            let digit = char::from(digit)
                .to_digit(16)
                .ok_or_else(|| self.error("invalid \\u escape"))?;
            unit = unit << 4 | digit;
        }
        self.pos += 6;
        Ok(unit)
    }

    fn number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        self.eat(b'-');
        // A leading zero stands alone: `01` isn't a number.
        if !self.eat(b'0') {
            self.digits()?;
        }
        if self.eat(b'.') {
            self.digits()?;
        }
        if self.eat(b'e') || self.eat(b'E') {
            let _signed = self.eat(b'+') || self.eat(b'-');
            self.digits()?;
        }
        match self.input[start..self.pos].parse::<f64>() {
            Ok(number) if number.is_finite() => Ok(JsonValue::Number(number)),
            _ => Err(self.error("number out of range before this")),
        }
    }

    /// Consumes one or more digits.
    fn digits(&mut self) -> Result<(), String> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(self.error("expected a digit"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(json: &str) -> String {
        match parse(json) {
            Ok(JsonValue::String(text)) => text,
            other => panic!("{json} gave {other:?}"),
        }
    }

    fn number(json: &str) -> f64 {
        parse(json).unwrap().as_f64().unwrap()
    }

    #[test]
    fn literals_and_surrounding_whitespace() {
        assert_eq!(parse(" null\n"), Ok(JsonValue::Null));
        assert_eq!(parse("\ttrue\r"), Ok(JsonValue::Bool(true)));
        assert_eq!(parse("false"), Ok(JsonValue::Bool(false)));
    }

    #[test]
    fn strings_keep_utf8_and_resolve_escapes() {
        assert_eq!(string(r#""""#), "");
        assert_eq!(string(r#""Dark Matter֎ é 🗡""#), "Dark Matter֎ é 🗡");
        assert_eq!(string(r#""a\n\r\t\"\\\/\b\fz""#), "a\n\r\t\"\\/\u{8}\u{C}z");
    }

    #[test]
    fn unicode_escapes_and_surrogate_pairs() {
        assert_eq!(string(r#""\u00e9\u00E9\u0000""#), "éé\0");
        assert_eq!(string(r#""x\uD83D\uDDE1y""#), "x🗡y");
        assert_eq!(string(r#""\uDBFF\uDFFF""#), "\u{10FFFF}");
    }

    #[test]
    fn bad_strings_are_refused() {
        for json in [
            r#"""#,
            r#""abc"#,
            r#""\"#,
            r#""\x""#,
            r#""\u12""#,
            r#""\u12"#,
            r#""\u+123""#,
            r#""\u00é""#,
            r#""\uD83D""#,
            r#""\uD83Dabcdef""#,
            r#""\uD83D\u0041""#,
            r#""\uDDE1""#,
            "\"a\nb\"",
        ] {
            assert!(parse(json).is_err(), "{json}");
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(number("0"), 0.0);
        assert_eq!(number("-780"), -780.0);
        assert_eq!(number("3.25"), 3.25);
        assert_eq!(number("-0.5e1"), -5.0);
        assert_eq!(number("2E+3"), 2000.0);
        assert_eq!(number("25e-1"), 2.5);
    }

    #[test]
    fn bad_numbers_are_refused() {
        for json in [
            "-", "+1", "01", "-01", ".5", "1.", "1.e2", "1e", "1e+", "0x10", "NaN", "Infinity",
            "1e999",
        ] {
            assert!(parse(json).is_err(), "{json}");
        }
    }

    #[test]
    fn integers_are_whole_and_in_range() {
        let integer = |json| parse(json).unwrap().as_i64();
        assert_eq!(integer("-42"), Some(-42));
        assert_eq!(integer("1.5e1"), Some(15));
        assert_eq!(integer("1.5"), None);
        assert_eq!(integer("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(integer("9223372036854775808"), None);
        assert_eq!(integer("\"1\""), None);
    }

    #[test]
    fn nested_containers() {
        let json = r#" { "a" : [ 1 , { "b" : [ ] } , "x" ] , "c" : { } } "#;
        let value = parse(json).unwrap();
        let array = value.get("a").unwrap().as_array().unwrap();
        assert_eq!(array.len(), 3);
        assert_eq!(array[0].as_i64(), Some(1));
        assert_eq!(array[1].get("b"), Some(&JsonValue::Array(Vec::new())));
        assert_eq!(array[2].as_str(), Some("x"));
        assert_eq!(value.get("c").unwrap().as_object(), Some(&[][..]));
        assert_eq!(value.get("missing"), None);
    }

    #[test]
    fn members_keep_their_order_and_the_last_duplicate_wins() {
        let value = parse(r#"{"z":1,"a":2,"z":3}"#).unwrap();
        let names: Vec<_> = value
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ["z", "a", "z"]);
        assert_eq!(value.get("z").unwrap().as_i64(), Some(3));
    }

    #[test]
    fn accessors_refuse_other_types() {
        let value = JsonValue::Bool(true);
        assert_eq!(value.as_object(), None);
        assert_eq!(value.get("a"), None);
        assert_eq!(value.as_str(), None);
        assert_eq!(value.as_f64(), None);
        assert_eq!(value.as_i64(), None);
        assert_eq!(value.as_array(), None);
    }

    #[test]
    fn malformed_documents_are_refused() {
        for json in [
            "",
            "  ",
            "{",
            "[",
            "[1",
            "[1,",
            "[1,]",
            "[,1]",
            "[1 2]",
            "]",
            "{\"a\"}",
            "{\"a\":}",
            "{\"a\":1,}",
            "{\"a\":1",
            "{a:1}",
            "{1:2}",
            "{\"a\" 1}",
            "tru",
            "nul",
            "True",
            "1 2",
            "{} x",
            "[1}",
            "é",
        ] {
            assert!(parse(json).is_err(), "{json}");
        }
    }

    #[test]
    fn errors_name_the_offset() {
        assert_eq!(parse("[1 2]").unwrap_err(), "expected ',' or ']' at byte 3");
    }

    #[test]
    fn nesting_is_limited() {
        let nested = |depth| "[".repeat(depth) + &"]".repeat(depth);
        assert!(parse(&nested(MAX_DEPTH)).is_ok());
        assert!(parse(&nested(MAX_DEPTH + 1)).is_err());
        assert!(parse(&"[".repeat(1_000_000)).is_err());
        assert!(parse(&"{\"a\":".repeat(1_000_000)).is_err());
        // Siblings don't add up.
        assert!(parse(&format!("[{}[]]", "[],".repeat(200))).is_ok());
    }
}
