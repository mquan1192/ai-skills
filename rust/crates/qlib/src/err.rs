//! Errors and exit codes (Q-3, C-EXIT-1…5). Source: `CfError`, `QError`, `Stop`, ad-hoc codes.

use std::fmt;

/// What kind of failure, and so which exit code and line prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Exit 1, line `REFUSED: …` on stderr.
    Refused,
    /// Exit 1, line `ERROR: …` on stderr (C-EXIT-5: also the old uncaught exception).
    Failed,
    /// Exit 2, line `<msg>` on stderr (C-EXIT-3).
    Usage,
    /// A command-specific code (03-commands.md § 4); `msg` printed as is when not empty.
    Code(i32),
}

/// The one error type of Q Kit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QErr {
    pub kind: Kind,
    pub msg: String,
}

impl QErr {
    pub fn refused(msg: impl Into<String>) -> Self {
        Self { kind: Kind::Refused, msg: msg.into() }
    }
    pub fn failed(msg: impl Into<String>) -> Self {
        Self { kind: Kind::Failed, msg: msg.into() }
    }
    pub fn usage(msg: impl Into<String>) -> Self {
        Self { kind: Kind::Usage, msg: msg.into() }
    }
    pub fn code(code: i32, msg: impl Into<String>) -> Self {
        Self { kind: Kind::Code(code), msg: msg.into() }
    }
    /// Exit code of this error (C-EXIT-1).
    pub fn exit_code(&self) -> i32 {
        match self.kind {
            Kind::Refused | Kind::Failed => 1,
            Kind::Usage => 2,
            Kind::Code(n) => n,
        }
    }
    /// The stderr line, without newline; empty = print nothing.
    pub fn line(&self) -> String {
        match self.kind {
            Kind::Refused => format!("REFUSED: {}", self.msg),
            Kind::Failed => format!("ERROR: {}", self.msg),
            Kind::Usage | Kind::Code(_) => self.msg.clone(),
        }
    }
}

impl fmt::Display for QErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.line())
    }
}

impl std::error::Error for QErr {}

impl From<std::io::Error> for QErr {
    fn from(e: std::io::Error) -> Self {
        QErr::failed(e.to_string())
    }
}

/// Print the error line (if any) through `out` and return the exit code. Every `dispatch` ends here.
pub fn finish(r: Result<i32, QErr>) -> i32 {
    match r {
        Ok(code) => code,
        Err(e) => {
            let line = e.line();
            if !line.is_empty() {
                crate::out::err_line(&line);
            }
            e.exit_code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_lines() {
        assert_eq!(QErr::refused("x").exit_code(), 1);
        assert_eq!(QErr::refused("x").line(), "REFUSED: x");
        assert_eq!(QErr::failed("y").line(), "ERROR: y");
        assert_eq!(QErr::usage("z").exit_code(), 2);
        assert_eq!(QErr::code(4, "").exit_code(), 4);
    }
}
