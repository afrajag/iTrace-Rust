use std::collections::VecDeque;
use std::io::{self, BufRead};

/// Simple whitespace tokenizer that also isolates braces as tokens and skips line comments starting with '#' or '%'.
pub struct Tokenizer<R: BufRead> {
    reader: R,
    buffer: VecDeque<String>,
}

impl<R: BufRead> Tokenizer<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            buffer: VecDeque::new(),
        }
    }

    /// Peek the next token without consuming.
    pub fn peek(&mut self) -> io::Result<Option<String>> {
        if self.buffer.is_empty() {
            self.fill_buffer()?;
        }
        Ok(self.buffer.front().cloned())
    }

    /// Consume and return the next token.
    pub fn next(&mut self) -> io::Result<Option<String>> {
        if self.buffer.is_empty() {
            self.fill_buffer()?;
        }
        Ok(self.buffer.pop_front())
    }

    /// Consume the next token if it matches the provided string.
    pub fn consume_if(&mut self, token: &str) -> io::Result<bool> {
        if let Some(next) = self.peek()? {
            if next == token {
                let _ = self.next()?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn fill_buffer(&mut self) -> io::Result<()> {
        let mut line = String::new();
        while self.buffer.is_empty() {
            line.clear();
            let bytes = self.reader.read_line(&mut line)?;
            if bytes == 0 {
                return Ok(());
            }
            for tok in split_line_into_tokens(&line) {
                self.buffer.push_back(tok);
            }
        }
        Ok(())
    }
}

fn split_line_into_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '#' || ch == '%' {
            break;
        }
        match ch {
            '"' => {
                let mut quoted = String::new();
                while let Some(q) = chars.next() {
                    if q == '"' {
                        break;
                    }
                    quoted.push(q);
                }
                if !quoted.is_empty() {
                    out.push(quoted);
                }
            }
            '{' | '}' | '[' | ']' => {
                if !current.is_empty() {
                    out.push(current.clone());
                    current.clear();
                }
                out.push(ch.to_string());
            }
            c if c.is_whitespace() => {
                if !current.is_empty() {
                    out.push(current.clone());
                    current.clear();
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}
