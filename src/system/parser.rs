use std::fs::File;
use std::io::{self, BufRead, BufReader, Cursor};

/// Line-oriented token parser mirroring the Parser helper.
/// Supports line comments starting with '%' or '#', block comments delimited by
/// `/*` and `*/`, quoted tokens, and simple typed accessors.
pub struct Parser {
    reader: Box<dyn BufRead>,
    line_tokens: Vec<String>,
    index: usize,
}

#[derive(Debug)]
pub enum ParserError {
    UnexpectedToken { expected: String, found: String },
    Io(io::Error),
}

impl From<io::Error> for ParserError {
    fn from(err: io::Error) -> Self {
        ParserError::Io(err)
    }
}

impl std::fmt::Display for ParserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParserError::UnexpectedToken { expected, found } => {
                write!(f, "Expecting {} found {}", expected, found)
            }
            ParserError::Io(err) => write!(f, "{}", err),
        }
    }
}

impl std::error::Error for ParserError {}

impl Parser {
    pub fn new(filename: &str) -> Result<Self, io::Error> {
        let file = File::open(filename)?;
        Ok(Self {
            reader: Box::new(BufReader::new(file)),
            line_tokens: Vec::new(),
            index: 0,
        })
    }

    pub fn close(&mut self) -> io::Result<()> {
        self.reader = Box::new(Cursor::new(Vec::new()));
        self.line_tokens.clear();
        self.index = 0;
        Ok(())
    }

    pub fn get_next_token(&mut self) -> Result<Option<String>, io::Error> {
        loop {
            let tok = self.fetch_next_token()?;
            match tok.as_deref() {
                None => return Ok(None),
                Some("/*") => {
                    // consume until end of block comment
                    loop {
                        match self.fetch_next_token()? {
                            Some(t) if t == "*/" => break,
                            Some(_) => continue,
                            None => return Ok(None),
                        }
                    }
                }
                Some(t) => return Ok(Some(t.to_string())),
            }
        }
    }

    pub fn peek_next_token(&mut self, tok: &str) -> Result<bool, io::Error> {
        loop {
            let t = self.fetch_next_token()?;
            match t.as_deref() {
                None => return Ok(false),
                Some("/*") => {
                    while let Some(next) = self.fetch_next_token()? {
                        if next == "*/" {
                            break;
                        }
                    }
                }
                Some(found) if found == tok => return Ok(true),
                Some(_) => {
                    if self.index > 0 {
                        self.index -= 1;
                    }
                    return Ok(false);
                }
            }
        }
    }

    fn fetch_next_token(&mut self) -> Result<Option<String>, io::Error> {
        if self.index < self.line_tokens.len() {
            let tok = self.line_tokens[self.index].clone();
            self.index += 1;
            return Ok(Some(tok));
        }

        self.read_next_line()?;
        if self.index < self.line_tokens.len() {
            let tok = self.line_tokens[self.index].clone();
            self.index += 1;
            Ok(Some(tok))
        } else {
            Ok(None)
        }
    }

    fn read_next_line(&mut self) -> Result<(), io::Error> {
        let mut line = String::new();
        self.line_tokens.clear();
        self.index = 0;

        let bytes = self.reader.read_line(&mut line)?;
        if bytes == 0 {
            return Ok(());
        }

        let mut tokens: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;

        for c in line.chars() {
            if current.is_empty() && (c == '%' || c == '#') {
                break;
            }

            let is_quote = c == '"';
            if is_quote {
                in_quotes = !in_quotes;
            }

            if !is_quote && (in_quotes || !c.is_whitespace()) {
                current.push(c);
            } else if !current.is_empty() {
                tokens.push(current.clone());
                current.clear();
            }
        }

        if !current.is_empty() {
            tokens.push(current);
        }

        self.line_tokens = tokens;
        Ok(())
    }

    pub fn get_next_code_block(&mut self) -> Result<String, ParserError> {
        self.check_next_token("<code>")?;
        let mut code = String::new();
        loop {
            let mut line = String::new();
            if self.reader.read_line(&mut line)? == 0 {
                return Err(ParserError::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Unexpected EOF while reading code block",
                )));
            }
            if line.trim() == "</code>" {
                return Ok(code);
            }
            code.push_str(&line);
        }
    }

    pub fn get_next_boolean(&mut self) -> Result<bool, io::Error> {
        Ok(self
            .get_next_token()?
            .unwrap_or_default()
            .eq_ignore_ascii_case("true"))
    }

    pub fn get_next_int(&mut self) -> Result<i32, io::Error> {
        let tok = self.get_next_token()?;
        tok.and_then(|t| t.parse::<i32>().ok())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Expected integer"))
    }

    pub fn get_next_float(&mut self) -> Result<f32, io::Error> {
        let tok = self.get_next_token()?;
        tok.and_then(|t| t.parse::<f32>().ok())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Expected float"))
    }

    pub fn check_next_token(&mut self, token: &str) -> Result<(), ParserError> {
        match self.get_next_token()? {
            Some(found) if found == token => Ok(()),
            Some(found) => Err(ParserError::UnexpectedToken {
                expected: token.to_string(),
                found,
            }),
            None => Err(ParserError::UnexpectedToken {
                expected: token.to_string(),
                found: "<eof>".to_string(),
            }),
        }
    }
}
