//! Who uses whom between the parts, and in which row of the map each part stands.

use super::parts::{Asks, Part, asks};
use crate::code::resolve::{Resolver, Tier};
use crate::core::{Res, Store, int, owned, s};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Relations of the index that say "this file needs that one".
const NEEDS: [&str; 4] = ["IMPORTS", "CALLS", "USES", "DEPENDS_ON"];

/// One part uses another.
#[derive(Debug, Default, Clone)]
pub struct Link {
    /// Files of the user that show it.
    pub files: BTreeSet<i64>,
    /// At least one place is certain.
    pub sure: bool,
    /// The manifest says so.
    pub declared: bool,
}

/// A symbol and who uses it.
#[derive(Debug, Default)]
pub struct Used {
    pub name: String,
    pub path: String,
    pub line: i64,
    sure: HashSet<i64>,
    all: HashSet<i64>,
}

impl Used {
    /// Files that certainly use it; where there is none, those that may.
    pub fn files(&self) -> usize {
        if self.sure.is_empty() { self.all.len() } else { self.sure.len() }
    }

    pub fn certain(&self) -> bool {
        !self.sure.is_empty()
    }
}

/// A file with code.
pub struct CodeFile {
    pub id: i64,
    pub path: String,
    pub test: bool,
}

pub fn code_files(store: &Store) -> Res<Vec<CodeFile>> {
    let rows = store.rows("SELECT id,path,test FROM code_files ORDER BY path", [])?;
    Ok(rows.iter().map(|r| CodeFile { id: int(r, "id").unwrap_or(0), path: owned(r, "path"), test: int(r, "test") == Some(1) }).collect())
}

/// What the code says about its parts.
#[derive(Default)]
pub struct Found {
    /// (user, used)
    pub links: BTreeMap<(usize, usize), Link>,
    /// Test files that call a part, or stand in its folder.
    pub tests: Vec<BTreeSet<i64>>,
    /// The symbols that the most other files use.
    pub used: Vec<Vec<Used>>,
}

/// Every call of the project, followed once. `part_of`: the part of each file by its id.
pub fn follow(store: &Store, files: &[CodeFile], part_of: &HashMap<i64, usize>, parts: &[Part]) -> Res<Found> {
    let mut out = Found { tests: vec![BTreeSet::new(); parts.len()], ..Found::default() };
    let mut used: HashMap<i64, Used> = HashMap::new();
    let tests: HashSet<i64> = files.iter().filter(|f| f.test).map(|f| f.id).collect();
    // Two Cargo packages: their manifests name all that they use, so a link that they do not name is wrong.
    let pairs: HashMap<(usize, usize), Asks> = parts.iter().enumerate().flat_map(|(a, x)| parts.iter().enumerate().map(move |(b, y)| ((a, b), asks(x, y)))).collect();
    let can = |from: Option<usize>, to: usize, test: bool| match from.filter(|f| *f != to).and_then(|f| pairs.get(&(f, to))) {
        Some(Asks::Never) => false,
        Some(Asks::Tests) => test,
        _ => true,
    };
    let r = Resolver::new(store);
    for file in files {
        let own = part_of.get(&file.id).copied();
        if let Some(list) = own.filter(|_| file.test).and_then(|p| out.tests.get_mut(p)) {
            list.insert(file.id);
        }
        for site in r.sites_in_file(file.id)? {
            let caller = site.source.map(|s| r.around(s)).transpose()?.flatten();
            let Some((tier @ (Tier::Sure | Tier::Likely), hits)) = &*r.resolve(&site, caller.as_deref())? else { continue };
            let Some(hit) = hits.first().filter(|h| h.file.id != file.id && !tests.contains(&h.file.id)) else { continue };
            let Some(target) = part_of.get(&hit.file.id).copied() else { continue };
            let sure = *tier == Tier::Sure;
            if !can(own, target, file.test) {
                continue;
            }
            if file.test {
                out.tests.get_mut(target).map(|t| t.insert(file.id));
                continue;
            }
            let u = used.entry(hit.id).or_insert_with(|| Used { name: hit.name.clone(), path: hit.file.path.clone(), line: hit.line, ..Used::default() });
            u.all.insert(file.id);
            if sure {
                u.sure.insert(file.id);
            }
            note(&mut out.links, own, target, file.id, sure);
        }
    }
    let ids: HashMap<&str, &CodeFile> = files.iter().map(|f| (f.path.as_str(), f)).collect();
    for row in store.rows(&format!("{PAIRS} AND e.relation IN ('{}')", NEEDS.join("','")), [])? {
        let (Some(a), Some(b)) = (ids.get(s(&row, "a")), ids.get(s(&row, "b")).filter(|b| !b.test)) else { continue };
        let own = part_of.get(&a.id).copied();
        let Some(target) = part_of.get(&b.id).copied().filter(|t| can(own, *t, a.test)) else { continue };
        if a.test {
            out.tests.get_mut(target).map(|t| t.insert(a.id));
        } else {
            note(&mut out.links, own, target, a.id, true);
        }
    }
    let asked: Vec<(usize, usize)> = pairs.iter().filter(|((a, b), asks)| a != b && **asks == Asks::Yes).map(|(pair, _)| *pair).collect();
    let name = |part: usize| parts.get(part).and_then(|p| p.manifest.as_ref()).map_or("", |m| m.name.as_str());
    for pair in &asked {
        // two packages of one name: the one that the code uses is meant
        let twins = asked.iter().filter(|o| o.0 == pair.0 && name(o.1) == name(pair.1)).count();
        if twins < 2 || out.links.contains_key(pair) {
            out.links.entry(*pair).or_default().declared = true;
        }
    }
    out.used = most_used(used, files, part_of, parts.len());
    Ok(out)
}

/// Files that lead to another file, by the index.
pub const PAIRS: &str = "SELECT DISTINCT e.path AS a, n.path AS b FROM edges e JOIN nodes n ON n.id=e.target WHERE e.state='CURRENT' AND e.path!=n.path";

fn note(links: &mut BTreeMap<(usize, usize), Link>, from: Option<usize>, to: usize, file: i64, sure: bool) {
    if let Some(from) = from.filter(|f| *f != to) {
        let link = links.entry((from, to)).or_default();
        link.files.insert(file);
        link.sure |= sure;
    }
}

fn most_used(used: HashMap<i64, Used>, files: &[CodeFile], part_of: &HashMap<i64, usize>, count: usize) -> Vec<Vec<Used>> {
    let home: HashMap<&str, usize> = files.iter().filter_map(|f| Some((f.path.as_str(), *part_of.get(&f.id)?))).collect();
    let mut out: Vec<Vec<Used>> = (0..count).map(|_| Vec::new()).collect();
    for u in used.into_values().filter(|u| u.files() > 1) {
        if let Some(list) = home.get(u.path.as_str()).and_then(|p| out.get_mut(*p)) {
            list.push(u);
        }
    }
    for list in &mut out {
        // where some users are certain, a symbol that only shares its name with a library is no candidate
        if list.iter().any(Used::certain) {
            list.retain(Used::certain);
        }
        list.sort_by(|a, b| (b.sure.len(), b.files(), &a.path, a.line).cmp(&(a.sure.len(), a.files(), &b.path, b.line)));
        list.truncate(super::LISTED);
    }
    out
}

/// The row of each part: a part stands below everything that uses it. `None`: no link at all. Parts that use each other in
/// a circle share a row; of two that use each other, the direction with more files counts.
pub fn rows(count: usize, links: &BTreeMap<(usize, usize), Link>) -> Vec<Option<usize>> {
    let weight = |a: usize, b: usize| links.get(&(a, b)).map_or(0, |l| if l.declared { usize::MAX } else { l.files.len() });
    let down: Vec<(usize, usize)> = links.keys().copied().filter(|(a, b)| a != b && weight(*a, *b) >= weight(*b, *a)).collect();
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (a, b) in &down {
        if let Some(list) = next.get_mut(*a) {
            list.push(*b);
        }
    }
    let reach: Vec<HashSet<usize>> = (0..count)
        .map(|start| {
            let (mut seen, mut open) = (HashSet::new(), vec![start]);
            while let Some(at) = open.pop() {
                open.extend(next.get(at).into_iter().flatten().copied().filter(|n| seen.insert(*n)));
            }
            seen
        })
        .collect();
    let to = |a: usize, b: usize| reach.get(a).is_some_and(|r| r.contains(&b));
    let mut row = vec![0_usize; count];
    for _ in 0..count {
        let before = row.clone();
        for (a, b) in &down {
            let above = row.get(*a).copied().unwrap_or(0);
            // those in one circle move together
            let step = usize::from(!to(*b, *a));
            if let Some(r) = row.get_mut(*b) {
                *r = (*r).max(above + step);
            }
        }
        if row == before {
            break;
        }
    }
    let linked: HashSet<usize> = links.keys().flat_map(|(a, b)| [*a, *b]).collect();
    row.into_iter().enumerate().map(|(i, r)| linked.contains(&i).then_some(r)).collect()
}

/// The order on the page: by row, and in a row each part near the ones that use it, so that fewer lines cross.
pub fn order(rows: &[Option<usize>], links: &BTreeMap<(usize, usize), Link>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let last = rows.iter().flatten().max().copied().unwrap_or(0);
    let mut place: HashMap<usize, usize> = HashMap::new();
    for row in 0..=last {
        let here = rows.iter().enumerate().filter(|(_, r)| **r == Some(row)).map(|(i, _)| i);
        // the mean place of the users, in thousandths of their row
        let mean = |part: usize| {
            let above: Vec<usize> = links.keys().filter(|(a, b)| *b == part && place.contains_key(a)).filter_map(|(a, _)| place.get(a).copied()).collect();
            above.iter().sum::<usize>() / above.len().max(1)
        };
        let mut here: Vec<(usize, usize)> = here.map(|i| (mean(i), i)).collect();
        here.sort_unstable();
        for (k, (_, i)) in here.iter().enumerate() {
            place.insert(*i, k * 1000 / here.len());
            out.push(*i);
        }
    }
    out.extend(rows.iter().enumerate().filter(|(_, r)| r.is_none()).map(|(i, _)| i));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(list: &[(usize, usize, i64)]) -> BTreeMap<(usize, usize), Link> {
        list.iter().map(|(a, b, n)| ((*a, *b), Link { files: (0..*n).collect(), ..Link::default() })).collect()
    }

    #[test]
    fn a_part_stands_below_all_that_use_it() {
        // 0 uses 1 and 2, 1 uses 2, nobody knows 3
        let l = links(&[(0, 1, 1), (0, 2, 1), (1, 2, 1)]);
        assert_eq!(rows(4, &l), [Some(0), Some(1), Some(2), None]);
        assert_eq!(order(&rows(4, &l), &l), [0, 1, 2, 3]);
    }

    #[test]
    fn a_circle_shares_a_row_and_the_stronger_direction_wins() {
        // 0 → 1 → 2 → 1 in equal numbers, both use 3
        let l = links(&[(0, 1, 1), (1, 2, 2), (2, 1, 2), (1, 3, 1), (2, 3, 1)]);
        assert_eq!(rows(4, &l), [Some(0), Some(1), Some(1), Some(2)]);
        let l = links(&[(0, 1, 9), (1, 0, 1)]);
        assert_eq!(rows(2, &l), [Some(0), Some(1)]);
        let mut l = links(&[(0, 1, 1), (1, 0, 9)]);
        l.entry((0, 1)).or_default().declared = true;
        assert_eq!(rows(2, &l), [Some(0), Some(1)]);
    }

    #[test]
    fn parts_follow_the_order_of_their_users() {
        let l = links(&[(0, 3, 1), (1, 2, 1)]);
        assert_eq!(order(&rows(4, &l), &l), [0, 1, 3, 2]);
    }
}
