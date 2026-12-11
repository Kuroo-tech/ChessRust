use crate::{MAX_TEXT_BYTES, PgnTag};

use super::PgnErrorKind;

pub(super) enum Token<'a> {
    Tag(PgnTag),
    Comment(&'a str),
    Atom(&'a str),
    Number(u64, usize),
    Nag(u8),
    Open,
    Close,
}

pub(super) struct Scanner<'a> {
    text: &'a str,
    pub offset: usize,
}

impl<'a> Scanner<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            offset: if text.starts_with('\u{feff}') { 3 } else { 0 },
        }
    }

    fn byte(&self) -> Option<u8> {
        self.text.as_bytes().get(self.offset).copied()
    }

    fn whitespace(&mut self) {
        while self.byte().is_some_and(|b| b.is_ascii_whitespace()) {
            self.offset += 1;
        }
    }

    pub fn peek(&mut self) -> Option<u8> {
        loop {
            self.whitespace();
            let start_of_line = self.offset == 0
                || (self.offset == 3 && self.text.starts_with('\u{feff}'))
                || matches!(
                    self.text.as_bytes().get(self.offset - 1),
                    Some(b'\r' | b'\n')
                );
            if self.byte() == Some(b'%') && start_of_line {
                self.line();
            } else {
                return self.byte();
            }
        }
    }

    pub fn next(&mut self) -> Result<Option<Token<'a>>, PgnErrorKind> {
        let Some(byte) = self.peek() else {
            return Ok(None);
        };
        let token = match byte {
            b'[' => Token::Tag(self.tag()?),
            b'{' => {
                self.offset += 1;
                let start = self.offset;
                while let Some(byte) = self.byte() {
                    if byte == b'}' {
                        break;
                    }
                    self.offset += 1;
                    if self.offset - start > MAX_TEXT_BYTES {
                        return Err(PgnErrorKind::Limit);
                    }
                }
                if self.byte() != Some(b'}') {
                    return Err(PgnErrorKind::UnexpectedEnd);
                }
                let text = &self.text[start..self.offset];
                self.offset += 1;
                Token::Comment(text)
            }
            b';' => {
                self.offset += 1;
                let start = self.offset;
                self.line();
                if self.offset - start > MAX_TEXT_BYTES {
                    return Err(PgnErrorKind::Limit);
                }
                Token::Comment(&self.text[start..self.offset])
            }
            b'(' => {
                self.offset += 1;
                Token::Open
            }
            b')' => {
                self.offset += 1;
                Token::Close
            }
            b'*' => {
                self.offset += 1;
                Token::Atom("*")
            }
            b'$' => {
                self.offset += 1;
                let start = self.offset;
                self.digits();
                let value = self.text[start..self.offset]
                    .parse()
                    .map_err(|_| PgnErrorKind::InvalidNag)?;
                Token::Nag(value)
            }
            b']' | b'}' | b'"' => return Err(PgnErrorKind::UnexpectedToken),
            b'0'..=b'9' => {
                let start = self.offset;
                self.digits();
                if self.byte() == Some(b'.') {
                    let number = self.text[start..self.offset]
                        .parse()
                        .map_err(|_| PgnErrorKind::MoveNumber)?;
                    let start_dots = self.offset;
                    while self.byte() == Some(b'.') {
                        self.offset += 1;
                    }
                    Token::Number(number, self.offset - start_dots)
                } else {
                    self.offset = start;
                    Token::Atom(self.atom()?)
                }
            }
            _ => Token::Atom(self.atom()?),
        };
        Ok(Some(token))
    }

    fn line(&mut self) {
        while self.byte().is_some_and(|b| !matches!(b, b'\n' | b'\r')) {
            self.offset += 1;
        }
    }

    fn digits(&mut self) {
        while self.byte().is_some_and(|b| b.is_ascii_digit()) {
            self.offset += 1;
        }
    }

    fn atom(&mut self) -> Result<&'a str, PgnErrorKind> {
        let start = self.offset;
        while self
            .byte()
            .is_some_and(|b| !b.is_ascii_whitespace() && !b"[]{}();$*\"".contains(&b))
        {
            self.offset += 1;
            if self.offset - start > 64 {
                return Err(PgnErrorKind::Limit);
            }
        }
        Ok(&self.text[start..self.offset])
    }

    fn tag(&mut self) -> Result<PgnTag, PgnErrorKind> {
        self.offset += 1;
        self.whitespace();
        let start = self.offset;
        while self
            .byte()
            .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            self.offset += 1;
            if self.offset - start > 64 {
                return Err(PgnErrorKind::Limit);
            }
        }
        let name = &self.text[start..self.offset];
        if name.is_empty()
            || name.starts_with('_')
            || !self.byte().is_some_and(|b| b.is_ascii_whitespace())
        {
            return Err(PgnErrorKind::InvalidTag);
        }
        self.whitespace();
        if self.byte() != Some(b'"') {
            return Err(PgnErrorKind::InvalidTag);
        }
        self.offset += 1;
        let mut value = String::new();
        loop {
            let ch = self.text[self.offset..]
                .chars()
                .next()
                .ok_or(PgnErrorKind::UnexpectedEnd)?;
            self.offset += ch.len_utf8();
            match ch {
                '"' => break,
                '\\' => {
                    let next = self
                        .byte()
                        .filter(|b| matches!(b, b'"' | b'\\'))
                        .ok_or(PgnErrorKind::InvalidTag)?;
                    self.offset += 1;
                    value.push(char::from(next));
                }
                ch if ch.is_control() => return Err(PgnErrorKind::InvalidTag),
                _ => value.push(ch),
            }
            if value.len() > MAX_TEXT_BYTES {
                return Err(PgnErrorKind::Limit);
            }
        }
        self.whitespace();
        if self.byte() != Some(b']') {
            return Err(PgnErrorKind::InvalidTag);
        }
        self.offset += 1;
        Ok(PgnTag {
            name: name.to_owned(),
            value,
        })
    }
}
