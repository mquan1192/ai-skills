//! The git calls of `scan_terms`. Every object asked for must come back whole: a short answer is an error.

use qlib::err::QErr;
use qlib::proc::{Opts, run};
use qlib::text;
use std::path::Path;

/// Objects per process. `proc::run` writes the whole input before it reads the output, so the input stays well
/// below the size of a pipe.
const BATCH: usize = 64;
/// Content per process (one bigger object is still read alone).
const BATCH_BYTES: u64 = 64 << 20;

pub struct Object {
    pub id: String,
    pub kind: String,
    size: u64,
}

/// `git -C <repo> <args>`; an error text goes through `mask` first.
pub fn git<S: AsRef<str>>(
    repo: &str,
    args: &[S],
    stdin: Option<Vec<u8>>,
    mask: &dyn Fn(&str) -> Result<String, QErr>,
) -> Result<Vec<u8>, QErr> {
    let mut words = vec!["-C", repo, "-c", "core.quotepath=off"];
    words.extend(args.iter().map(AsRef::as_ref));
    let out = run(Path::new("git"), &words, &Opts { stdin, ..Opts::default() })
        .map_err(|_| QErr::usage("scan_terms: the git command was not found"))?;
    if out.code != Some(0) {
        let message = mask(text::strip(&String::from_utf8_lossy(&out.stderr)))?;
        let command = args.first().map_or("", AsRef::as_ref);
        return Err(QErr::usage(format!("scan_terms: git {command} failed: {}", text::slice(&message, 0, Some(200)))));
    }
    Ok(out.stdout)
}

/// Kind and size of every object, in the given order; `None` = the object is not in this repository.
pub fn stat(
    repo: &str,
    ids: &[&str],
    mask: &dyn Fn(&str) -> Result<String, QErr>,
) -> Result<Vec<Option<Object>>, QErr> {
    let mut out = Vec::with_capacity(ids.len());
    for part in ids.chunks(BATCH) {
        let input = part.iter().map(|id| format!("{id}\n")).collect::<String>().into_bytes();
        let answer = git(repo, &["cat-file", "--batch-check"], Some(input), mask)?;
        let answer = String::from_utf8_lossy(&answer).into_owned();
        let mut lines = answer.lines();
        for id in part {
            let words: Vec<&str> = lines.next().unwrap_or_default().split(' ').collect();
            out.push(match words.as_slice() {
                [found, kind, size] if found == id => Some(Object {
                    id: (*found).to_owned(),
                    kind: (*kind).to_owned(),
                    size: size.parse().map_err(|_| unreadable(id))?,
                }),
                [found, "missing"] if found == id => None,
                _ => return Err(unreadable(id)),
            });
        }
    }
    Ok(out)
}

pub fn unreadable(id: &str) -> QErr {
    QErr::usage(format!("scan_terms: git object {} cannot be read", short(id)))
}

pub fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

/// Read the objects in order and give each to `f(index, content)`.
pub fn read(
    repo: &str,
    objects: &[&Object],
    mask: &dyn Fn(&str) -> Result<String, QErr>,
    mut f: impl FnMut(usize, &[u8]) -> Result<(), QErr>,
) -> Result<(), QErr> {
    let mut at = 0;
    while at < objects.len() {
        let mut bytes = 0;
        let part: Vec<&&Object> = objects
            .iter()
            .skip(at)
            .take(BATCH)
            .enumerate()
            .take_while(|(i, o)| {
                bytes += o.size;
                *i == 0 || bytes <= BATCH_BYTES
            })
            .map(|(_, o)| o)
            .collect();
        let input = part.iter().map(|o| format!("{}\n", o.id)).collect::<String>().into_bytes();
        let answer = git(repo, &["cat-file", "--batch"], Some(input), mask)?;
        let mut rest = answer.as_slice();
        for o in &part {
            let head = format!("{} {} {}\n", o.id, o.kind, o.size);
            let size = usize::try_from(o.size).map_err(|_| unreadable(&o.id))?;
            let body = rest.strip_prefix(head.as_bytes()).ok_or_else(|| unreadable(&o.id))?;
            match (body.get(..size), body.get(size)) {
                (Some(content), Some(b'\n')) => f(at, content)?,
                _ => return Err(unreadable(&o.id)),
            }
            rest = body.get(size + 1..).unwrap_or_default();
            at += 1;
        }
        if !rest.is_empty() || part.is_empty() {
            return Err(QErr::usage("scan_terms: git cat-file gave an unexpected answer"));
        }
    }
    Ok(())
}
