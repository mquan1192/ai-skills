//! Port of tools/scan_terms.py @335d3b0309e3: find private words before something is shared, without
//! printing them. This is the only check before content becomes public, so it fails closed: what cannot be read,
//! unpacked or matched is an error (exit 1 or 2), never "no hit".
//!
//! More than the Python reports (never less): a folder that cannot be listed is an error; `--git-staged` with a
//! sub-folder scans the whole index, as the list of staged names is of the whole repository; `--git` also reads a
//! blob that a ref points to directly; a git object that is missing or short is an error.
//! Less in four places, on purpose: folder mode leaves out a cargo build folder that git ignores and tracks nothing of
//! (`is_cargo_output`), the `bin/` that the start program built in a plugin, on the same terms (`is_plugin_bin`), the search index of this repository, on the same terms (`is_kb_cache`), and the `.git` file of a worktree (it holds a path of this machine, and git never stores it).

mod archive;
mod git;
mod matchers;
mod release;

pub use matchers::{Glob, load_allow};
pub use release::{release_binary_hits, release_binary_scan};

use git::{Object, git, short};
use matchers::{BUILTIN_COUNT, Matcher, builtin, decode_sig, fold, load_terms};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{out, text};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const VERSION: &str = "1.2.1";
const ARCHIVE_SUFFIXES: [&str; 4] = [".zip", ".docx", ".xlsx", ".pptx"];
const MAX_ARCHIVE_DEPTH: usize = 3;

static SPEC: Spec = Spec::new(
    "qdev scan-terms",
    &[
        Opt::value("git").help("scan the history of this git repository"),
        Opt::value("git-staged").help("scan the files staged in this git repository"),
        Opt::value("message").help("scan a commit message file"),
        Opt::append("rev").help("git rev-list argument for --git (repeatable)"),
        Opt::append("ref").help("ref name to scan with --rev (repeatable)"),
        Opt::value("terms").help("term list file (one term per line), kept outside the repository; required"),
        Opt::value("allow").help("allow list of accepted hits (default: $AI_SKILLS_ALLOW)"),
        Opt::value("receipt").help("write a JSON receipt (counts only) to this file"),
        Opt::append("exclude").help("file name pattern to skip (repeatable)"),
        Opt::flag("show-terms").help("print the matched word instead of term#<n> (own machine only, never in CI)"),
    ],
    &[Pos::optional("target").help("folder, file or archive to scan")],
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Meta {
    /// Content and file names: every matcher.
    No,
    /// Commit messages, authors, tags, ref names: not `<email>`.
    Yes,
}

struct Scanner {
    matchers: Vec<Matcher>,
    list_binary: bool,
    excludes: Vec<Glob>,
    skip_paths: HashSet<PathBuf>,
    show_terms: bool,
    allow: Vec<(String, Glob)>,
    hits: usize,
    allowed: usize,
    places: HashSet<String>,
    counts: BTreeMap<&'static str, usize>,
}

/// `data.decode("utf-16-le" / "utf-16-be", "replace")`.
fn decode_utf16(data: &[u8], big_endian: bool) -> String {
    let mut units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| if big_endian { u16::from_be_bytes(*p) } else { u16::from_le_bytes(*p) })
        .collect();
    // one byte too many: one replacement character, that also stands for an open surrogate before it
    if data.len() % 2 == 1 && !units.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
        units.push(0xFFFD);
    }
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// UTF-16 text by its BOM or its zero-byte pattern: decoded. `None` = binary.
fn utf16_text(data: &[u8]) -> Option<String> {
    if let Some(rest) = data.strip_prefix(b"\xff\xfe") {
        return Some(decode_utf16(rest, false));
    }
    if let Some(rest) = data.strip_prefix(b"\xfe\xff") {
        return Some(decode_utf16(rest, true));
    }
    let head = data.get(..data.len().min(8192)).unwrap_or_default();
    if head.len() < 4 {
        return None;
    }
    let zeros = |first: usize| -> f64 {
        let half = head.iter().skip(first).step_by(2);
        half.clone().filter(|b| **b == 0).count() as f64 / half.count() as f64
    };
    let (even, odd) = (zeros(0), zeros(1));
    if odd > 0.3 && even < 0.05 {
        return Some(decode_utf16(data, false));
    }
    if even > 0.3 && odd < 0.05 {
        return Some(decode_utf16(data, true));
    }
    None
}

/// The text inside of a binary file: as UTF-8 and as UTF-16 (both alignments).
fn binary_views(data: &[u8]) -> [String; 3] {
    [
        String::from_utf8_lossy(data).into_owned(),
        decode_utf16(data, false),
        decode_utf16(data.get(1..).unwrap_or_default(), false),
    ]
}

fn is_archive(name: &str) -> bool {
    let name = name.to_lowercase();
    ARCHIVE_SUFFIXES.iter().any(|s| name.ends_with(s))
}

/// The last part of a `/` path.
fn last_part(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Scanner {
    fn count(&mut self, key: &'static str) {
        *self.counts.entry(key).or_default() += 1;
    }

    /// Indexes of every matcher that finds something in `s`.
    fn find(&self, s: &str, meta: Meta) -> Result<Vec<usize>, QErr> {
        let folded = fold(s);
        let mut found = Vec::new();
        for (i, m) in self.matchers.iter().enumerate() {
            if (meta == Meta::No || m.in_metadata) && m.found_in(&folded)? {
                found.push(i);
            }
        }
        Ok(found)
    }

    /// `s` with every match replaced by its label: every path, ref name and git error is printed through this.
    fn mask(&self, s: &str) -> Result<String, QErr> {
        let folded = fold(s);
        let mut masked = folded.clone();
        for m in &self.matchers {
            masked = m.mask(&masked)?;
        }
        Ok(if masked == folded { text::nfc(s) } else { masked })
    }

    fn report(&mut self, shown: &str, line: usize, index: usize, key: &str, name: bool) {
        let Some(m) = self.matchers.get(index) else { return };
        if self.allow.iter().any(|(label, glob)| *label == m.label && glob.matches(key)) {
            self.allowed += 1;
            return;
        }
        let label = if self.show_terms && !m.word.starts_with('<') { &m.word } else { &m.label };
        out::line(&format!("{shown}:{line}: {label}{}", if name { " [name]" } else { "" }));
        self.hits += 1;
        self.places.insert(shown.to_owned());
    }

    fn check_name(&mut self, shown: &str, name: &str, key: &str, meta: Meta) -> Result<(), QErr> {
        for index in self.find(name, meta)? {
            self.report(shown, 0, index, key, true);
        }
        Ok(())
    }

    fn check_lines(&mut self, shown: &str, content: &str, key: &str, meta: Meta, comments: bool) -> Result<(), QErr> {
        for (i, line) in text::splitlines(content, false).into_iter().enumerate() {
            if !comments && line.starts_with('#') {
                continue;
            }
            for index in self.find(line, meta)? {
                self.report(shown, i + 1, index, key, false);
            }
        }
        Ok(())
    }

    fn check_text(&mut self, shown: &str, data: &[u8], key: &str) -> Result<(), QErr> {
        let bom = data.starts_with(b"\xff\xfe") || data.starts_with(b"\xfe\xff");
        let content = if bom || data.iter().take(8192).any(|b| *b == 0) {
            utf16_text(data)
        } else {
            Some(decode_sig(data))
        };
        if let Some(content) = content {
            return self.check_lines(shown, &content, key, Meta::No, true);
        }
        self.count("binary");
        if self.list_binary {
            out::line(&format!(
                "binary: {shown}: raw bytes scanned, compressed content not readable; check by hand"
            ));
        }
        let mut found = BTreeSet::new();
        for view in binary_views(data) {
            found.extend(self.find(&view, Meta::No)?);
        }
        for index in found {
            self.report(shown, 0, index, key, false);
        }
        Ok(())
    }

    fn excluded(&self, name: &str) -> bool {
        // as fnmatch.fnmatch: case-insensitive on Windows only (`main` folds the pattern too)
        let name = qlib::fs::normcase(name);
        self.excludes.iter().any(|g| g.matches(&name))
    }

    /// Content of one file (from disk, an archive, the index or a git blob).
    fn scan_blob(&mut self, shown: &str, key: &str, name: &str, data: &[u8], depth: usize) -> Result<(), QErr> {
        if depth < MAX_ARCHIVE_DEPTH
            && is_archive(name)
            && let Some(members) = archive::members(data).map_err(|e| cannot_read(shown, &e.msg))?
        {
            return self.scan_archive(shown, key, data, &members, depth + 1);
        }
        self.count("files");
        self.check_text(shown, data, key)
    }

    fn scan_archive(
        &mut self,
        shown: &str,
        key: &str,
        data: &[u8],
        members: &[archive::Member],
        depth: usize,
    ) -> Result<(), QErr> {
        for m in members {
            let name = m.name.trim_end_matches('/');
            let inner = format!("{shown}!{}", self.mask(name)?);
            let inner_key = format!("{key}!{name}");
            self.check_name(&inner, name, &inner_key, Meta::No)?;
            if m.is_dir() {
                continue;
            }
            let payload = m.read(data).map_err(|e| cannot_read(&inner, &e.msg))?;
            self.scan_blob(&inner, &inner_key, &m.name, &payload, depth)?;
        }
        Ok(())
    }

    // ---- folder / file mode ----

    /// `abs` = the path as the skip list holds it.
    fn scan_file(&mut self, path: &Path, abs: &Path, rel: &str) -> Result<(), QErr> {
        let name = last_part(rel);
        if self.excluded(name) || self.skip_paths.contains(abs) {
            return Ok(());
        }
        let shown = self.mask(rel)?;
        let key = rel.split_once('/').map_or(rel, |(_, k)| k);
        self.check_name(&shown, name, key, Meta::No)?;
        let data = std::fs::read(path).map_err(|e| cannot_read(&shown, &e.to_string()))?;
        self.scan_blob(&shown, key, name, &data, 0)
    }

    fn scan_path(&mut self, target: &str) -> Result<(), QErr> {
        let root = qlib::fs::abspath(Path::new(target));
        let base = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !Path::new(target).is_dir() {
            return self.scan_file(Path::new(target), &root, &base);
        }
        let mut open = vec![(root, base)];
        while let Some((folder, rel)) = open.pop() {
            let (dirs, files, builds) = list(&folder).map_err(|e| match self.mask(&rel) {
                Ok(shown) => cannot_read(&shown, &e.to_string()),
                Err(e) => e,
            })?;
            for _ in 0..builds {
                self.count("skipped build folder(s)");
            }
            let below = |name: &OsString| format!("{rel}/{}", name.to_string_lossy());
            for (name, _) in &dirs {
                let rel = below(name);
                let key = rel.split_once('/').map_or(rel.as_str(), |(_, k)| k);
                self.check_name(&self.mask(&rel)?, &name.to_string_lossy(), key, Meta::No)?;
            }
            for name in &files {
                let path = folder.join(name);
                self.scan_file(&path, &path, &below(name))?;
            }
            // a link to a folder is named above and not entered
            open.extend(dirs.iter().rev().filter(|(_, link)| !link).map(|(n, _)| (folder.join(n), below(n))));
        }
        Ok(())
    }

    // ---- commit message mode ----

    fn scan_message(&mut self, path: &str) -> Result<(), QErr> {
        let data = std::fs::read(path).map_err(|e| cannot_read("message", &e.to_string()))?;
        self.count("messages");
        self.check_lines("message", &decode_sig(&data), "message", Meta::Yes, false)
    }

    // ---- git modes ----

    fn git<S: AsRef<str>>(&self, repo: &str, args: &[S]) -> Result<Vec<u8>, QErr> {
        git(repo, args, None, &|s| self.mask(s))
    }

    fn git_text<S: AsRef<str>>(&self, repo: &str, args: &[S]) -> Result<String, QErr> {
        Ok(String::from_utf8_lossy(&self.git(repo, args)?).into_owned())
    }

    fn scan_git_history(&mut self, repo: &str, revs: &[String], refs: &[String]) -> Result<(), QErr> {
        let (revs, refs) = if revs.is_empty() {
            let listed = self.git_text(repo, &["for-each-ref", "--format=%(refname)"])?;
            (vec!["--all".to_owned()], listed.split('\n').filter(|r| !r.is_empty()).map(str::to_owned).collect())
        } else {
            (revs.to_vec(), refs.to_vec())
        };
        for name in &refs {
            self.count("refs");
            self.check_name(&format!("ref {}", self.mask(name)?), name, &format!("ref:{name}"), Meta::Yes)?;
        }
        let with_revs = |head: &[&str]| -> Vec<String> {
            head.iter().map(|s| (*s).to_owned()).chain(revs.iter().cloned()).chain(["--".to_owned()]).collect()
        };

        // commits: message, author, committer
        let log = self.git_text(repo, &with_revs(&["log", "-z", "--format=%H%x01%an <%ae>%x01%cn <%ce>%x01%B"]))?;
        for record in log.split('\0').map(|r| r.trim_start_matches('\n')).filter(|r| !r.is_empty()) {
            let parts: Vec<&str> = record.splitn(4, '\x01').collect();
            let [id, author, committer, message] = parts.as_slice() else {
                return Err(QErr::usage("scan_terms: git log gave an unexpected answer"));
            };
            self.count("commits");
            let who = format!("{author} / {committer}");
            self.check_name(&format!("commit {} author", short(id)), &who, "commit:author", Meta::Yes)?;
            let shown = format!("commit {} message", short(id));
            self.check_lines(&shown, message, "commit:message", Meta::Yes, true)?;
        }

        // every object reachable: paths and blob contents
        let listed = self.git_text(repo, &with_revs(&["rev-list", "--objects"]))?;
        let mut ids: Vec<&str> = Vec::new();
        let mut first_path: HashMap<&str, &str> = HashMap::new();
        let mut paths = BTreeSet::new();
        for (id, path) in listed.split('\n').filter(|r| !r.is_empty()).map(|r| r.split_once(' ').unwrap_or((r, ""))) {
            if !path.is_empty() {
                paths.insert(path);
            }
            match first_path.get_mut(id) {
                Some(old) if old.is_empty() => *old = path,
                Some(_) => {}
                None => {
                    ids.push(id);
                    first_path.insert(id, path);
                }
            }
        }
        for path in paths {
            self.count("paths");
            self.check_name(&format!("path {}", self.mask(path)?), path, path, Meta::No)?;
        }
        let mut blobs: Vec<Object> = Vec::new();
        let mut tags: Vec<Object> = Vec::new();
        for (id, found) in ids.iter().zip(git::stat(repo, &ids, &|s| self.mask(s))?) {
            let object = found.ok_or_else(|| git::unreadable(id))?;
            let path = first_path.get(id).copied().unwrap_or_default();
            match object.kind.as_str() {
                "tag" => tags.push(object),
                "blob" if !self.excluded(last_part(path)) => blobs.push(object),
                _ => {}
            }
        }
        // annotated tag objects reachable from the scanned revisions, whatever ref name they are pushed to
        self.read_objects(repo, &tags, |s, _, id, data| {
            s.count("tags");
            let shown = format!("tag {} message", short(id));
            s.check_lines(&shown, &String::from_utf8_lossy(data), "tag:message", Meta::Yes, true)
        })?;
        self.read_objects(repo, &blobs, |s, _, id, data| {
            let path = first_path.get(id).copied().unwrap_or_default();
            s.count("blobs");
            let shown = format!("blob {} {}", short(id), s.mask(path)?);
            s.scan_blob(&shown, path, last_part(path), data, 0)
        })
    }

    fn read_objects(
        &mut self,
        repo: &str,
        objects: &[Object],
        mut f: impl FnMut(&mut Scanner, usize, &str, &[u8]) -> Result<(), QErr>,
    ) -> Result<(), QErr> {
        let list: Vec<&Object> = objects.iter().collect();
        // a failure of cat-file names no path: nothing to mask with `self`, which `f` holds
        git::read(repo, &list, &|_| Ok("cat-file".to_owned()), |i, data| match list.get(i) {
            Some(o) => f(self, i, &o.id, data),
            None => Ok(()),
        })
    }

    fn scan_git_staged(&mut self, top: &str) -> Result<(), QErr> {
        let args = ["diff", "--cached", "--name-only", "--no-relative", "-z", "--diff-filter=ACMRT"];
        let names = self.git_text(top, &args)?;
        let mut wanted: BTreeMap<&str, Option<(bool, &str)>> =
            names.split('\0').filter(|n| !n.is_empty()).map(|n| (n, None)).collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let index = self.git_text(top, &["ls-files", "-s", "-z"])?;
        for (meta, path) in index.split('\0').filter_map(|e| e.split_once('\t')) {
            if let Some(slot) = wanted.get_mut(path) {
                let mut words = meta.split(' ');
                let submodule = words.next() == Some("160000");
                *slot = words.next().map(|id| (submodule, id));
            }
        }
        let mut entries: Vec<(&str, bool, &str)> = Vec::new();
        for (path, entry) in wanted {
            if self.excluded(last_part(path)) || self.is_skipped(top, path) {
                continue;
            }
            let Some((submodule, id)) = entry else {
                return Err(QErr::usage(format!("scan_terms: {} is staged but not in the index", self.mask(path)?)));
            };
            entries.push((path, submodule, id));
        }
        // the commit of a submodule is not an object of this repository: only its path is scanned
        let (modules, entries): (Vec<_>, Vec<_>) = entries.into_iter().partition(|(_, submodule, _)| *submodule);
        for (path, _, _) in modules {
            self.count("files");
            self.check_name(&self.mask(path)?, path, path, Meta::No)?;
        }
        let ids: Vec<&str> = entries.iter().map(|(_, _, id)| *id).collect();
        let mut objects = Vec::with_capacity(ids.len());
        for (id, found) in ids.iter().zip(git::stat(top, &ids, &|s| self.mask(s))?) {
            objects.push(found.ok_or_else(|| git::unreadable(id))?);
        }
        self.read_objects(top, &objects, |s, i, _, data| {
            let Some((path, _, _)) = entries.get(i) else { return Ok(()) };
            let shown = s.mask(path)?;
            s.check_name(&shown, path, path, Meta::No)?;
            s.scan_blob(&shown, path, last_part(path), data, 0)
        })
    }

    /// The allow list itself, when it lies in the repository.
    fn is_skipped(&self, top: &str, path: &str) -> bool {
        !self.skip_paths.is_empty() && self.skip_paths.contains(&same_path(&format!("{top}/{path}")))
    }
}

/// First bytes of the `CACHEDIR.TAG` that cargo writes into its build folder.
const CACHE_TAG: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";
/// First bytes of the `.git` file of a worktree or a submodule.
const GIT_LINK: &[u8] = b"gitdir: ";

fn starts_with(file: &Path, head: &[u8]) -> bool {
    use std::io::Read;
    let mut got = Vec::new();
    std::fs::File::open(file).is_ok_and(|f| f.take(head.len() as u64).read_to_end(&mut got).is_ok()) && got == head
}

/// `git -C <folder> <args>` of the repository that holds `folder`, whatever a hook set: (exit code, stdout).
fn git_at(folder: &Path, args: &[&str]) -> Option<(i32, Vec<u8>)> {
    let folder = folder.to_str()?;
    let opts = qlib::proc::Opts { env: crate::repo_lib::no_git_vars(), ..qlib::proc::Opts::default() };
    let words: Vec<&str> = ["-C", folder].into_iter().chain(args.iter().copied()).collect();
    let out = qlib::proc::run(Path::new("git"), &words, &opts).ok()?;
    Some((out.code?, out.stdout))
}

/// Is `folder/name` a cargo build folder that can be left out? Only when cargo wrote it (`CACHEDIR.TAG` and
/// `.rustc_info.json`), git ignores it and git tracks nothing below it. Any doubt, no git included, means it is
/// scanned. What is staged or committed is scanned by the git modes.
fn is_cargo_output(folder: &Path, name: &OsString) -> bool {
    let sub = folder.join(name);
    if sub.is_symlink() || !sub.join(".rustc_info.json").is_file() || !starts_with(&sub.join("CACHEDIR.TAG"), CACHE_TAG) {
        return false;
    }
    name.to_str().is_some_and(|name| untracked(folder, name))
}

/// Is `folder/name` the `bin/` that the start program built in a plugin folder (its `boot/` and `plugin.json` are next to
/// it)? It holds downloaded programs, where a scan of raw bytes finds short words by chance; `qdev program-check` is the
/// check for those. As above, only when git ignores it and tracks nothing below it.
fn is_plugin_bin(folder: &Path, name: &OsString) -> bool {
    name == "bin"
        && !folder.join(name).is_symlink()
        && folder.join("boot").join("SHA256SUMS").is_file()
        && folder.join(".claude-plugin").join("plugin.json").is_file()
        && untracked(folder, "bin")
}

/// Is `folder/name` the `cache/` where `q kb` keeps its index (`.qkb/config.json` is next to it)? It is a database made from
/// the files that this scan reads anyway; in its packed parts short words turn up by chance, and it holds the path of this
/// machine. As above, only when git ignores it and tracks nothing below it.
fn is_kb_cache(folder: &Path, name: &OsString) -> bool {
    name == "cache"
        && !folder.join(name).is_symlink()
        && folder.file_name().is_some_and(|f| f == ".qkb")
        && folder.join("config.json").is_file()
        && untracked(folder, "cache")
}

/// Git ignores `folder/name` and tracks nothing below it.
fn untracked(folder: &Path, name: &str) -> bool {
    let path = format!("./{name}"); // never read as pathspec magic
    // `Bin/x` in git and `bin/` on disk are one folder where the file system ignores case
    let tracked = format!(":(icase,literal)./{name}");
    git_at(folder, &["check-ignore", "-q", &path]).is_some_and(|(code, _)| code == 0)
        && git_at(folder, &["ls-files", "-z", "--", &tracked])
            .is_some_and(|(code, tracked)| code == 0 && tracked.is_empty())
}

/// Folders (with "is a link") and files, both sorted by name, and the number of build folders left out. `.git` holds git's own data, not content (the git
/// modes scan history); it, the `.git` file of a worktree, a cargo build folder, the `bin/` of a plugin and the index of `q kb` are left out.
type Listing = (Vec<(OsString, bool)>, Vec<OsString>, usize);

fn list(folder: &Path) -> std::io::Result<Listing> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut builds = 0;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if !entry.path().is_dir() {
            if name != ".git" || !starts_with(&entry.path(), GIT_LINK) {
                files.push(name);
            }
        } else if name == ".git" {
        } else if is_cargo_output(folder, &name) || is_plugin_bin(folder, &name) || is_kb_cache(folder, &name) {
            builds += 1;
        } else {
            dirs.push((name, entry.file_type()?.is_symlink()));
        }
    }
    dirs.sort();
    files.sort();
    Ok((dirs, files, builds))
}

/// Exit 1; `shown` is masked.
fn cannot_read(shown: &str, why: &str) -> QErr {
    QErr::failed(format!("scan_terms: cannot read {shown}: {why}"))
}

/// A form of path that compares equal for the same place (case, 8.3 short names, links).
fn same_path(path: &str) -> PathBuf {
    let real = qlib::fs::realpath(Path::new(path));
    PathBuf::from(qlib::fs::normcase(&real.to_string_lossy()))
}

/// `qdev scan-terms …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let usage = |why: String| QErr::usage(format!("scan_terms: {why}"));
    let given = |s: Option<&'_ str>| s.filter(|v| !v.is_empty()).map(str::to_owned);
    let terms_file = a
        .value("terms")
        .ok_or_else(|| QErr::usage("qdev scan-terms: the following arguments are required: --terms"))?;
    let modes: Vec<(&'static str, String)> = [
        ("target", given(a.pos("target"))),
        ("git", given(a.value("git"))),
        ("git-staged", given(a.value("git-staged"))),
        ("message", given(a.value("message"))),
    ]
    .into_iter()
    .filter_map(|(name, v)| v.map(|v| (name, v)))
    .collect();
    let [(mode, place)] = modes.as_slice() else {
        return Err(usage("give exactly one of <target>, --git, --git-staged, --message".into()));
    };
    let (revs, refs) = (a.values("rev"), a.values("ref"));
    if !(revs.is_empty() && refs.is_empty()) && *mode != "git" {
        return Err(usage("--rev and --ref work only with --git".into()));
    }
    if !Path::new(place).exists() {
        let dashes = if *mode == "target" { "" } else { "--" };
        return Err(usage(format!("{dashes}{mode} not found")));
    }
    let mut matchers = load_terms(Path::new(terms_file))?;
    let terms = matchers.len();
    matchers.extend(builtin()?);
    let allow_file = match a.value("allow") {
        Some(f) => f.to_owned(),
        None => std::env::var_os("AI_SKILLS_ALLOW").map(|v| v.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    let allow = if allow_file.is_empty() { Vec::new() } else { load_allow(Path::new(&allow_file))? };
    let allow_rules = allow.len();
    let allow_file = Some(allow_file.as_str()).filter(|f| !f.is_empty());
    let skip_paths = if *mode == "target" {
        [Some(terms_file), allow_file].into_iter().flatten().map(|p| qlib::fs::abspath(Path::new(p))).collect()
    } else {
        allow_file.into_iter().map(same_path).collect()
    };
    let mut s = Scanner {
        matchers,
        list_binary: *mode == "git-staged" || (*mode == "git" && !revs.is_empty()),
        excludes: a.values("exclude").iter().map(|p| Glob::new(&qlib::fs::normcase(p))).collect(),
        skip_paths,
        show_terms: a.flag("show-terms"),
        allow,
        hits: 0,
        allowed: 0,
        places: HashSet::new(),
        counts: BTreeMap::from([("files", 0)]),
    };
    let receipt_file = a.value("receipt").filter(|r| !r.is_empty());
    let mut head = None;
    match *mode {
        "target" => s.scan_path(place)?,
        "message" => s.scan_message(place)?,
        _ => {
            let top = s.git_text(place, &["rev-parse", "--show-toplevel"])?;
            let top = top.trim_end_matches(['\n', '\r']);
            let inside = |p: &str| same_path(p).starts_with(same_path(top));
            if inside(terms_file) {
                return Err(usage("the term list is inside the repository; keep it outside and never commit it".into()));
            }
            if receipt_file.is_some_and(inside) {
                return Err(usage("write the receipt outside the repository".into()));
            }
            if *mode == "git" {
                s.scan_git_history(place, revs, refs)?;
                let id = s.git_text(place, &["rev-parse", "--verify", "-q", "HEAD^{commit}"]);
                head = Some(id.map(|h| text::strip(&h).to_owned()).unwrap_or_default());
            } else {
                s.scan_git_staged(top)?;
            }
        }
    }
    let counts: Vec<String> = s.counts.iter().map(|(k, n)| format!("{n} {k}")).collect();
    out::line(&format!(
        "scan_terms: {mode}: {} hit(s) in {} place(s), {} accepted; scanned {}; {terms} listed term(s) + {BUILTIN_COUNT} built-in",
        s.hits,
        s.places.len(),
        s.allowed,
        counts.join(", "),
    ));
    if let Some(path) = receipt_file {
        let mut receipt: Vec<(&str, Value)> = vec![
            ("tool", "scan_terms".into()),
            ("version", VERSION.into()),
            ("mode", (*mode).into()),
            ("terms", terms.into()),
            ("builtin", BUILTIN_COUNT.into()),
            ("allow_rules", allow_rules.into()),
            ("hits", s.hits.into()),
            ("accepted", s.allowed.into()),
            ("result", if s.hits > 0 { "FAIL" } else { "PASS" }.into()),
            ("at", qlib::time::Clock::system().now_utc().format("%Y-%m-%dT%H:%M:%SZ").to_string().into()),
        ];
        receipt.extend(head.map(|h| ("head", h.into())));
        receipt.extend(s.counts.iter().map(|(k, n)| (*k, (*n).into())));
        write_receipt(Path::new(path), receipt)?;
    }
    Ok(i32::from(s.hits > 0))
}

fn write_receipt(path: &Path, receipt: Vec<(&str, Value)>) -> Result<(), QErr> {
    let map: pyjson::Map<String, Value> = receipt.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
    let opts = pyjson::Opts { ensure_ascii: true, indent: Some(2), sort_keys: true, compact: false };
    let path = qlib::fs::abspath(path);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    qlib::fs::atomic_write_with(&path, format!("{}\n", pyjson::dumps(&Value::Object(map), opts)).as_bytes(), ".scan-receipt-")
}
