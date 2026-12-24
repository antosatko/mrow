//! A small JSON reader for the game's answers.

use std::{collections::BTreeMap, ops::Index};

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// As written, so entity ids keep every digit.
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

/// What is not there reads as `Null`, like a wrong key.
static NULL: Json = Json::Null;

impl Json {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut reader = Reader { text, at: 0 };
        let value = reader.value()?;
        reader.space();
        if reader.at < text.len() {
            return Err(reader.wrong("the end"));
        }
        Ok(value)
    }

    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(fields) => fields.get(key),
            _ => None,
        }
    }

    /// The number, or NaN, which no comparison holds for.
    pub fn number(&self) -> f32 {
        match self {
            Self::Number(number) => number.parse().unwrap_or(f32::NAN),
            _ => f32::NAN,
        }
    }

    /// A whole number such as an entity's id, or 0.
    pub fn whole(&self) -> u64 {
        match self {
            Self::Number(number) => number.parse().unwrap_or(0),
            _ => 0,
        }
    }

    pub fn truth(&self) -> bool {
        *self == Self::Bool(true)
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            _ => "",
        }
    }

    pub fn items(&self) -> &[Self] {
        match self {
            Self::List(items) => items,
            _ => &[],
        }
    }

    pub fn vec3(&self) -> [f32; 3] {
        [0, 1, 2].map(|index| self[index].number())
    }
}

impl Index<&str> for Json {
    type Output = Self;

    fn index(&self, key: &str) -> &Self {
        self.get(key).unwrap_or(&NULL)
    }
}

impl Index<usize> for Json {
    type Output = Self;

    fn index(&self, index: usize) -> &Self {
        self.items().get(index).unwrap_or(&NULL)
    }
}

/// `text` as a JSON string, with its quotes.
pub fn quoted(text: &str) -> String {
    let mut quoted = String::from('"');
    for letter in text.chars() {
        match letter {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            letter if letter < ' ' => quoted.push_str(&format!("\\u{:04x}", letter as u32)),
            letter => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn wrong(&self, wanted: &str) -> String {
        format!("JSON: expected {wanted} at {}", self.at)
    }

    fn space(&mut self) {
        let rest = &self.text[self.at..];
        self.at += rest.len() - rest.trim_start().len();
    }

    fn eat(&mut self, word: &str) -> bool {
        self.space();
        let found = self.text[self.at..].starts_with(word);
        if found {
            self.at += word.len();
        }
        found
    }

    fn value(&mut self) -> Result<Json, String> {
        self.space();
        match self.text[self.at..].chars().next() {
            Some('{') => self.object(),
            Some('[') => self.list(),
            Some('"') => self.string().map(Json::Text),
            _ if self.eat("null") => Ok(Json::Null),
            _ if self.eat("true") => Ok(Json::Bool(true)),
            _ if self.eat("false") => Ok(Json::Bool(false)),
            _ => {
                let rest = &self.text[self.at..];
                let end = (rest.find(|c: char| !c.is_ascii_digit() && !"+-.eE".contains(c)))
                    .unwrap_or(rest.len());
                if rest[..end].parse::<f64>().is_err() {
                    return Err(self.wrong("a value"));
                }
                self.at += end;
                Ok(Json::Number(rest[..end].to_owned()))
            }
        }
    }

    fn list(&mut self) -> Result<Json, String> {
        let mut items = Vec::new();
        self.eat("[");
        while !self.eat("]") {
            if !items.is_empty() && !self.eat(",") {
                return Err(self.wrong("a comma"));
            }
            items.push(self.value()?);
        }
        Ok(Json::List(items))
    }

    fn object(&mut self) -> Result<Json, String> {
        let mut fields = BTreeMap::new();
        self.eat("{");
        while !self.eat("}") {
            if !fields.is_empty() && !self.eat(",") {
                return Err(self.wrong("a comma"));
            }
            self.space();
            let key = self.string()?;
            if !self.eat(":") {
                return Err(self.wrong("a colon"));
            }
            fields.insert(key, self.value()?);
        }
        Ok(Json::Object(fields))
    }

    fn string(&mut self) -> Result<String, String> {
        if !self.eat("\"") {
            return Err(self.wrong("a string"));
        }
        let mut found = String::new();
        let mut letters = self.text[self.at..].char_indices();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '"' => {
                    self.at += at + 1;
                    return Ok(found);
                }
                '\\' => match letters.next().map(|(_, letter)| letter) {
                    Some('n') => found.push('\n'),
                    Some('t') => found.push('\t'),
                    Some('r') => found.push('\r'),
                    Some('b') => found.push('\u{8}'),
                    Some('f') => found.push('\u{c}'),
                    Some('u') => {
                        let digits: String = letters.by_ref().take(4).map(|(_, c)| c).collect();
                        let code = u32::from_str_radix(&digits, 16).unwrap_or(0xfffd);
                        found.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    Some(letter) => found.push(letter),
                    None => break,
                },
                letter => found.push(letter),
            }
        }
        Err(self.wrong("the end of a string"))
    }
}
