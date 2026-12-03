use super::ParseError;

#[derive(Default)]
pub(super) struct Grammar {
    parens: i32,
    has_case: bool,
    dangling: Option<&'static str>,
    closed: bool,
}

impl Grammar {
    pub(super) fn word(&mut self, text: &str, quoted: bool) {
        self.has_case |= !quoted && text == "case";
        self.dangling = None;
        self.closed = false;
    }

    pub(super) fn redirect(&mut self) {
        self.dangling = None;
    }

    pub(super) fn control(&mut self, op: &'static str, empty: bool) -> Result<(), ParseError> {
        match op {
            "(" => {
                self.parens += 1;
                self.closed = false;
            }
            ")" => {
                self.parens -= 1;
                if self.parens < 0 && !self.has_case {
                    return Err(ParseError::new("a closing bracket has no opening one"));
                }
                self.closed = true;
            }
            "&&" | "||" | "|" | "|&" => {
                if empty && !self.closed {
                    return Err(ParseError::new(&format!("{op} has no command before it")));
                }
                self.dangling = Some(op);
                self.closed = false;
            }
            _ => {
                self.dangling = None;
                self.closed = false;
            }
        }
        Ok(())
    }

    pub(super) fn end(&self) -> Result<(), ParseError> {
        if let Some(op) = self.dangling {
            return Err(ParseError::new(&format!("the command ends with {op}")));
        }
        if self.parens != 0 && !self.has_case {
            return Err(ParseError::new("a bracket is never closed"));
        }
        Ok(())
    }
}
