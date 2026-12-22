//! CSV. Source: `csv` (3 files): reader with quotes and embedded newlines, writer with `\r\n` rows.
//! A port of the state machine of CPython 3.12 `Modules/_csv.c` with the default dialect (`"` quote, doubled
//! quotes, not strict); only the delimiter is a parameter.

use crate::err::QErr;

/// `csv.field_size_limit()`.
const FIELD_LIMIT: usize = 131_072;

/// One record: `reader.line_num` after it was read, and its fields (an empty line gives no field).
pub type Record = (usize, Vec<String>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    StartRecord,
    StartField,
    InField,
    Quoted,
    QuoteInQuoted,
    EatCrNl,
}

struct Reader {
    st: St,
    field: String,
    size: usize,
    row: Vec<String>,
    delim: char,
}

impl Reader {
    fn save(&mut self) {
        self.row.push(std::mem::take(&mut self.field));
        self.size = 0;
    }

    fn add(&mut self, c: char) -> Result<(), QErr> {
        if self.size >= FIELD_LIMIT {
            return Err(QErr::failed(format!("field larger than field limit ({FIELD_LIMIT})")));
        }
        self.field.push(c);
        self.size += 1;
        Ok(())
    }

    /// `parse_process_char`; `None` is the end of one input line.
    fn step(&mut self, c: Option<char>) -> Result<(), QErr> {
        let eol = matches!(c, None | Some('\n' | '\r'));
        let after_eol = if c.is_none() { St::StartRecord } else { St::EatCrNl };
        if self.st == St::StartRecord {
            if c.is_none() {
                return Ok(());
            }
            if eol {
                self.st = St::EatCrNl;
                return Ok(());
            }
            self.st = St::StartField;
        }
        match self.st {
            St::StartRecord => {}
            St::StartField | St::InField | St::QuoteInQuoted if eol => {
                self.save();
                self.st = after_eol;
            }
            St::StartField | St::InField | St::QuoteInQuoted if c == Some(self.delim) => {
                self.save();
                self.st = St::StartField;
            }
            St::StartField if c == Some('"') => self.st = St::Quoted,
            St::QuoteInQuoted if c == Some('"') => {
                self.add('"')?;
                self.st = St::Quoted;
            }
            St::StartField | St::InField | St::QuoteInQuoted => {
                if let Some(c) = c {
                    self.add(c)?;
                }
                self.st = St::InField;
            }
            St::Quoted => match c {
                None => {}
                Some('"') => self.st = St::QuoteInQuoted,
                Some(c) => self.add(c)?,
            },
            St::EatCrNl => {
                if c.is_none() {
                    self.st = St::StartRecord;
                } else if !eol {
                    return Err(QErr::failed(
                        "new-line character seen in unquoted field - do you need to open the file with newline=''?",
                    ));
                }
            }
        }
        Ok(())
    }
}

/// The lines a text file opened with `newline=""` yields: each keeps its `\n`, `\r` or `\r\n`.
fn physical_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let cut = match rest.find(['\n', '\r']) {
            None => rest.len(),
            Some(p) if rest.get(p..).is_some_and(|r| r.starts_with("\r\n")) => p + 2,
            Some(p) => p + 1,
        };
        let (line, tail) = rest.split_at(cut);
        out.push(line);
        rest = tail;
    }
    out
}

/// `[(rd.line_num, row) for row in rd]` with `rd = csv.reader(f, delimiter=delim)`, `f` opened with `newline=""`.
pub fn records(text: &str, delim: char) -> Result<Vec<Record>, QErr> {
    let mut rd = Reader { st: St::StartRecord, field: String::new(), size: 0, row: Vec::new(), delim };
    let mut out = Vec::new();
    let mut line_num = 0;
    for line in physical_lines(text) {
        line_num += 1;
        for c in line.chars() {
            rd.step(Some(c))?;
        }
        rd.step(None)?;
        if rd.st == St::StartRecord {
            out.push((line_num, std::mem::take(&mut rd.row)));
        }
    }
    if rd.st == St::Quoted {
        // an unclosed quote at the end of the text: the field so far is kept (not strict)
        rd.save();
        out.push((line_num, rd.row));
    }
    Ok(out)
}

/// `list(csv.reader(text))`.
pub fn read(text: &str) -> Result<Vec<Vec<String>>, QErr> {
    Ok(records(text, ',')?.into_iter().map(|r| r.1).collect())
}

/// `csv.writer(f).writerows(rows)` (default dialect: `\r\n`, minimal quoting).
pub fn write(rows: &[Vec<String>]) -> Result<String, QErr> {
    let mut out = String::new();
    for row in rows {
        let alone = row.len() == 1;
        for (i, f) in row.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            // a row of one empty field is written `""`, so that it is not read back as an empty line
            if f.contains([',', '"', '\r', '\n']) || (alone && f.is_empty()) {
                out.push('"');
                out.push_str(&f.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(f);
            }
        }
        out.push_str("\r\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(t: &str) -> Vec<(usize, Vec<String>)> {
        records(t, ',').unwrap()
    }

    #[test]
    fn like_python_reader() {
        // Python 3.12.6: [(r.line_num, x) for x in r], r = csv.reader(io.StringIO(t, newline=""))
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            rec("a,b\r\n\"x, y\",2\n\n\"m\nn\",3"),
            vec![(1, s(&["a", "b"])), (2, s(&["x, y", "2"])), (3, vec![]), (5, s(&["m\nn", "3"]))]
        );
        assert_eq!(rec("a\"b,\"c\"\"d\"e,"), vec![(1, s(&["a\"b", "c\"de", ""]))]);
        assert_eq!(rec("x,\"open\nend"), vec![(2, s(&["x", "open\nend"]))]);
        assert_eq!(rec("a\rb"), vec![(1, s(&["a"])), (2, s(&["b"]))]);
        assert_eq!(records("a\tb,c", '\t').unwrap(), vec![(1, s(&["a", "b,c"]))]);
        assert!(records(&"x".repeat(FIELD_LIMIT + 1), ',').is_err());
    }

    #[test]
    fn like_python_writer() {
        let rows = vec![vec!["a".into(), "b,c".into(), "d\"e".into()], vec![String::new()], vec![], vec!["x\ny".into(), String::new()]];
        assert_eq!(write(&rows).unwrap(), "a,\"b,c\",\"d\"\"e\"\r\n\"\"\r\n\r\n\"x\ny\",\r\n");
    }
}
