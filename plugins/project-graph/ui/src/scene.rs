//! What is drawn: cells and the lines between them, placed. Two scenes are made from
//! what the core answers: every file with the links between files (`files`), and one
//! file with its nodes, who uses them and what they use (`symbols`).
//!
//! A line always runs from the cell that uses to the cell that is used, and the scene
//! holds one line for each pair of cells however many edges are stored between them:
//! their kinds and their number are kept on the line. An edge is never dropped: one of
//! the file itself leaves the file's own cell, one whose target no recorded file holds
//! ends in a cell of its own, and one of a node into itself is a mark on the node.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Edge, FileDetail, Link, Mark, Overview, split};

/// A side cell.
pub const W: f64 = 230.0;
/// A node of the file in focus: wider, for its summary.
pub const WIDE: f64 = 330.0;
pub const H: f64 = 46.0;
const GAP_X: f64 = 130.0;
const GAP_Y: f64 = 14.0;

/// What a cell stands for; a click leads there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    File(String),
    /// A folder drawn as one cell, its files inside.
    Folder(String),
    Node {
        path: String,
        name: String,
    },
    /// A name an edge leads to that no recorded file holds.
    Unresolved(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    /// A file nothing is recorded about.
    Missing,
    Folder,
    Node,
    /// A node or a file outside the file in focus, or outside the folder looked into.
    Outside,
    Unresolved,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub kind: Kind,
    pub target: Target,
    pub title: String,
    /// A short word at the right of the title: a node's kind, a file's count of nodes.
    pub badge: String,
    /// What it is, for the filter by kind: a node's kind, `file` or `folder`.
    pub what: String,
    /// The second line: a file's folder, a node's summary.
    pub sub: String,
    /// What is wrong with it, at the right of the second line.
    pub note: String,
    /// The whole of it, shown when the pointer rests on the cell.
    pub tip: String,
    pub stale: bool,
    /// It has no summary.
    pub bare: bool,
    /// What a search looks in, in lower case.
    pub find: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    /// From the right side of one cell to the left side of another.
    Across,
    /// Between two cells of one column, around their right side.
    Inner,
}

/// Every stored edge from one cell to another, as one line with an arrow at `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    pub shape: Shape,
    pub kinds: Vec<String>,
    /// How many stored edges it stands for.
    pub count: u32,
    pub stale: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub cells: Vec<Cell>,
    pub lines: Vec<Line>,
    pub width: f64,
    pub height: f64,
}

impl Scene {
    pub fn find(&self, target: &Target) -> Option<usize> {
        self.cells.iter().position(|cell| &cell.target == target)
    }

    fn measure(mut self) -> Self {
        self.width = self.cells.iter().map(|c| c.x + c.w).fold(0.0, f64::max);
        self.height = self.cells.iter().map(|c| c.y + c.h).fold(0.0, f64::max);
        self
    }
}

#[derive(Default)]
struct Tally {
    kinds: BTreeSet<String>,
    count: u32,
    stale: bool,
}

impl Tally {
    fn add(&mut self, kind: &str, stale: bool) {
        self.kinds.insert(kind.to_owned());
        self.count += 1;
        self.stale |= stale;
    }
}

fn lines(tallies: BTreeMap<(usize, usize, Shape), Tally>) -> Vec<Line> {
    tallies
        .into_iter()
        .map(|((from, to, shape), tally)| Line {
            from,
            to,
            shape,
            kinds: tally.kinds.into_iter().collect(),
            count: tally.count,
            stale: tally.stale,
        })
        .collect()
}

fn plural(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// How the files are drawn.
#[derive(Debug, Clone, Copy, Default)]
pub struct Files<'a> {
    /// Files nothing is recorded about are drawn too.
    pub missing: bool,
    /// A folder is one cell until it is opened.
    pub grouped: bool,
    /// The folders opened, when grouped.
    pub open: Option<&'a BTreeSet<String>>,
    /// Only this folder's files and what they are linked with.
    pub within: Option<&'a str>,
}

impl Files<'_> {
    fn inside(&self, path: &str) -> bool {
        match self.within {
            Some(folder) if !folder.is_empty() => path
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/')),
            _ => true,
        }
    }

    /// The cell a file is drawn in: its own, or the outermost folder of it not opened.
    /// A folder in `lone` (the only thing in the folder holding it) is open: one cell for
    /// the whole project tells nothing.
    pub fn unit(&self, path: &str, lone: &BTreeSet<String>) -> Target {
        let (_, folder) = split(path);
        if self.grouped && !folder.is_empty() {
            let mut prefix = String::with_capacity(folder.len());
            for part in folder.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                // The folder looked into is open, and so is every folder holding it.
                let looked_into = self.within.is_some_and(|within| {
                    within == prefix
                        || within
                            .strip_prefix(prefix.as_str())
                            .is_some_and(|rest| rest.starts_with('/'))
                });
                let opened =
                    lone.contains(&prefix) || self.open.is_some_and(|open| open.contains(&prefix));
                if !looked_into && !opened {
                    return Target::Folder(prefix);
                }
            }
        }
        Target::File(path.to_owned())
    }
}

/// The folders that are all their parent holds (at the top, all the project holds), down
/// to the first level where there is a choice.
pub fn lone_folders<'a>(paths: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    // What each folder holds: its folders, and whether it holds a file.
    let mut held: BTreeMap<String, (BTreeSet<String>, bool)> = BTreeMap::new();
    for path in paths {
        let (_, folder) = split(path);
        held.entry(folder.to_owned()).or_default().1 = true;
        let mut child = folder;
        while !child.is_empty() {
            let parent = split(child).1;
            held.entry(parent.to_owned())
                .or_default()
                .0
                .insert(child.to_owned());
            child = parent;
        }
    }
    let mut lone = BTreeSet::new();
    let mut at = String::new();
    while let Some((folders, file)) = held.get(&at) {
        if *file || folders.len() != 1 {
            break;
        }
        at = folders.iter().next().cloned().unwrap_or_default();
        lone.insert(at.clone());
    }
    lone
}

/// What is told about a cell of the files' view: a file, or a folder of them.
#[derive(Default)]
struct Sum {
    files: u32,
    described: u32,
    stale: u32,
    missing: u32,
    lines: u64,
    nodes: u32,
    bare: u32,
    /// Edges to names no recorded file holds.
    unresolved: u32,
    /// Edges that stay inside the cell.
    inner: u32,
    /// Outside the folder looked into, drawn for a link with it.
    outside: bool,
    /// An end of an edge the overview does not list.
    unlisted: bool,
}

/// Every file and the links between files, a folder at a time when grouped.
///
/// A cell is made for every listed file (or its folder) and for every end of a stored
/// edge, so no edge is dropped: the edges between two cells are one line with their
/// count and kinds, the edges inside one cell are counted on it, and those to a name
/// no recorded file holds are counted on the cell they leave. Cells and lines are made
/// in the order of their paths, so the same graph is drawn the same way whatever order
/// the core answered in.
pub fn files(overview: &Overview, edges: &[Edge], how: &Files) -> Scene {
    let lone = lone_folders(overview.files.iter().map(|entry| entry.path.as_str()));
    let unit = |path: &str| how.unit(path, &lone);
    let mut sums: BTreeMap<Target, Sum> = BTreeMap::new();
    let marks: BTreeMap<&str, Mark> = overview
        .files
        .iter()
        .map(|entry| (entry.path.as_str(), entry.mark))
        .collect();
    for entry in &overview.files {
        if (!how.missing && entry.mark == Mark::Missing) || !how.inside(&entry.path) {
            continue;
        }
        let sum = sums.entry(unit(&entry.path)).or_default();
        sum.files += 1;
        sum.lines += entry.lines;
        sum.nodes += entry.nodes;
        sum.bare += entry.bare;
        match entry.mark {
            Mark::Described => sum.described += 1,
            Mark::Stale => {
                sum.described += 1;
                sum.stale += 1;
            }
            Mark::Missing => sum.missing += 1,
        }
    }
    let mut tallies: BTreeMap<(Target, Target), Tally> = BTreeMap::new();
    for edge in edges {
        let to = edge.to_path.as_deref();
        if !how.inside(&edge.path) && !to.is_some_and(|to| how.inside(to)) {
            continue;
        }
        let from = unit(&edge.path);
        // An end that is not drawn yet: out of the folder looked into, or not listed.
        let mut place = |unit: &Target, path: &str| {
            sums.entry(unit.clone()).or_insert_with(|| Sum {
                outside: !how.inside(path),
                unlisted: !marks.contains_key(path),
                ..Sum::default()
            });
        };
        place(&from, &edge.path);
        if let Some(to) = to {
            place(&unit(to), to);
        }
        let Some(to) = to else {
            sums.entry(from).or_default().unresolved += 1;
            continue;
        };
        let to_unit = unit(to);
        if to_unit == from {
            sums.entry(from).or_default().inner += 1;
        } else {
            tallies
                .entry((from, to_unit))
                .or_default()
                .add(&edge.kind, edge.stale);
        }
    }
    let index: BTreeMap<&Target, usize> = sums.keys().enumerate().map(|(at, t)| (t, at)).collect();
    let lines: Vec<Line> = tallies
        .iter()
        .map(|((from, to), tally)| Line {
            from: index[from],
            to: index[to],
            shape: Shape::Across,
            kinds: tally.kinds.iter().cloned().collect(),
            count: tally.count,
            stale: tally.stale,
        })
        .collect();
    let pairs: Vec<(usize, usize)> = lines.iter().map(|line| (line.from, line.to)).collect();
    let spots = layers(sums.len(), &pairs);
    // A circle stands in one column: its lines run around the column's right side.
    let lines = lines
        .into_iter()
        .map(|line| Line {
            shape: if spots[line.from].0 == spots[line.to].0 {
                Shape::Inner
            } else {
                Shape::Across
            },
            ..line
        })
        .collect();
    let cells = sums
        .iter()
        .zip(spots)
        .map(|((target, sum), (x, y))| match target {
            Target::Folder(folder) => folder_cell(folder, sum, x, y),
            _ => {
                let path = match target {
                    Target::File(path) => path.as_str(),
                    _ => "",
                };
                let mark = marks.get(path).copied().unwrap_or(Mark::Missing);
                file_cell(path, mark, sum, x, y)
            }
        })
        .collect();
    Scene {
        cells,
        lines,
        ..Scene::default()
    }
    .measure()
}

/// What a file's or a folder's edges that stay in it or lead nowhere say.
fn edge_notes(sum: &Sum, notes: &mut Vec<String>, tip: &mut String) {
    if sum.inner > 0 {
        tip.push_str(&format!(
            "\n{} inside",
            plural(sum.inner, "link stays", "links stay")
        ));
    }
    if sum.unresolved > 0 {
        notes.push(format!("{} not in graph", sum.unresolved));
        tip.push_str(&format!(
            "\n{} to names no recorded file holds",
            plural(sum.unresolved, "edge leads", "edges lead")
        ));
    }
}

fn file_cell(path: &str, mark: Mark, sum: &Sum, x: f64, y: f64) -> Cell {
    let (name, folder) = split(path);
    let mut notes = Vec::new();
    if sum.bare > 0 {
        notes.push(format!("{} no summary", sum.bare));
    }
    let state = match mark {
        _ if sum.unlisted => "not in the project's files any more",
        Mark::Described => "described",
        Mark::Stale => "stale: changed since it was described",
        Mark::Missing => "not described",
    };
    let mut tip = format!("{path}\n{state}");
    if sum.files > 0 {
        tip.push_str(&format!(" · {}", plural(sum.lines as u32, "line", "lines")));
        if mark != Mark::Missing {
            tip.push_str(&format!(" · {}", plural(sum.nodes, "node", "nodes")));
        }
    }
    if sum.bare > 0 {
        tip.push_str(&format!(
            "\n{} without a summary",
            plural(sum.bare, "node", "nodes")
        ));
    }
    edge_notes(sum, &mut notes, &mut tip);
    if sum.outside {
        tip.push_str("\noutside the folder looked into");
    }
    Cell {
        x,
        y,
        w: W,
        h: H,
        kind: if sum.outside {
            Kind::Outside
        } else if mark == Mark::Missing {
            Kind::Missing
        } else {
            Kind::File
        },
        target: Target::File(path.to_owned()),
        title: name.to_owned(),
        badge: if mark == Mark::Missing || sum.files == 0 {
            String::new()
        } else {
            sum.nodes.to_string()
        },
        what: "file".to_owned(),
        sub: folder.to_owned(),
        note: notes.join(" · "),
        tip,
        stale: mark == Mark::Stale,
        bare: sum.bare > 0,
        find: path.to_lowercase(),
    }
}

fn folder_cell(folder: &str, sum: &Sum, x: f64, y: f64) -> Cell {
    let (name, parent) = split(folder);
    let mut notes = Vec::new();
    if sum.stale > 0 {
        notes.push(format!("{} stale", sum.stale));
    }
    if sum.bare > 0 {
        notes.push(format!("{} no summary", sum.bare));
    }
    let mut tip = format!(
        "{folder}/\n{}: {} described, {} stale, {} not described · {}",
        plural(sum.files, "file", "files"),
        sum.described,
        sum.stale,
        sum.missing,
        plural(sum.nodes, "node", "nodes"),
    );
    if sum.bare > 0 {
        tip.push_str(&format!(
            "\n{} without a summary",
            plural(sum.bare, "node", "nodes")
        ));
    }
    edge_notes(sum, &mut notes, &mut tip);
    if sum.outside {
        tip.push_str("\noutside the folder looked into");
    }
    tip.push_str("\nDouble-click to open it");
    Cell {
        x,
        y,
        w: W,
        h: H,
        kind: if sum.outside {
            Kind::Outside
        } else {
            Kind::Folder
        },
        target: Target::Folder(folder.to_owned()),
        title: format!("{name}/"),
        badge: if sum.files > 0 {
            plural(sum.files, "file", "files")
        } else {
            String::new()
        },
        what: "folder".to_owned(),
        sub: parent.to_owned(),
        note: notes.join(" · "),
        tip,
        stale: sum.stale > 0,
        bare: sum.bare > 0,
        find: format!("{folder}/").to_lowercase(),
    }
}

/// The strongly connected components of a graph (Tarjan's, without recursion): cells
/// that reach each other get one number.
fn components(out: &[Vec<usize>]) -> Vec<usize> {
    const NONE: usize = usize::MAX;
    let count = out.len();
    let (mut index, mut low) = (vec![NONE; count], vec![0; count]);
    let (mut on_stack, mut stack) = (vec![false; count], Vec::new());
    let mut part = vec![NONE; count];
    let (mut next, mut parts) = (0, 0);
    for root in 0..count {
        if index[root] != NONE {
            continue;
        }
        let mut calls = vec![(root, 0usize)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&(at, edge)) = calls.last() {
            if let Some(&to) = out[at].get(edge) {
                if let Some(top) = calls.last_mut() {
                    top.1 += 1;
                }
                if index[to] == NONE {
                    index[to] = next;
                    low[to] = next;
                    next += 1;
                    stack.push(to);
                    on_stack[to] = true;
                    calls.push((to, 0));
                } else if on_stack[to] {
                    low[at] = low[at].min(index[to]);
                }
                continue;
            }
            calls.pop();
            if let Some(&(parent, _)) = calls.last() {
                low[parent] = low[parent].min(low[at]);
            }
            if low[at] == index[at] {
                while let Some(cell) = stack.pop() {
                    on_stack[cell] = false;
                    part[cell] = parts;
                    if cell == at {
                        break;
                    }
                }
                parts += 1;
            }
        }
    }
    part
}

/// Where each of `count` cells goes: the linked ones in columns from who uses to who is
/// used, so that every arrow between columns points right; cells that reach each other
/// round a circle share a column, and their lines run around its right side. The cells
/// with no link stand in rows under them.
///
/// Layered rather than force-directed: the direction of a link is read from where the
/// cells stand, and the same graph always stands the same way (no seed, no iterations to
/// converge), so a refresh moves nothing that did not change.
fn layers(count: usize, pairs: &[(usize, usize)]) -> Vec<(f64, f64)> {
    let mut out = vec![Vec::new(); count];
    let mut near = vec![Vec::new(); count];
    for &(from, to) in pairs {
        out[from].push(to);
        near[from].push(to);
        near[to].push(from);
    }
    let linked: Vec<bool> = near.iter().map(|near| !near.is_empty()).collect();
    // Circles are one column: a component's column is one past the furthest component
    // that uses it.
    let part = components(&out);
    let parts = part.iter().map(|at| at + 1).max().unwrap_or(0);
    let forward: BTreeSet<(usize, usize)> = pairs
        .iter()
        .map(|&(from, to)| (part[from], part[to]))
        .filter(|(from, to)| from != to)
        .collect();
    let mut waits = vec![0usize; parts];
    let mut after = vec![Vec::new(); parts];
    for &(from, to) in &forward {
        waits[to] += 1;
        after[from].push(to);
    }
    let mut part_column = vec![0usize; parts];
    let mut ready: Vec<usize> = (0..parts).filter(|&at| waits[at] == 0).collect();
    while let Some(at) = ready.pop() {
        for &to in &after[at] {
            part_column[to] = part_column[to].max(part_column[at] + 1);
            waits[to] -= 1;
            if waits[to] == 0 {
                ready.push(to);
            }
        }
    }
    let column: Vec<usize> = (0..count).map(|at| part_column[part[at]]).collect();
    let columns = (0..count)
        .filter(|&at| linked[at])
        .map(|at| column[at] + 1)
        .max()
        .unwrap_or(0);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); columns];
    for at in (0..count).filter(|&at| linked[at]) {
        rows[column[at]].push(at);
    }
    // Fewer crossings: a cell goes near the middle of those it is linked with in the
    // columns before it, then of those after it, a few times over.
    let mut height = vec![0.0f64; count];
    let settle = |rows: &Vec<Vec<usize>>, height: &mut Vec<f64>| {
        for row in rows {
            for (at, &cell) in row.iter().enumerate() {
                height[cell] = (at as f64 + 0.5) / row.len() as f64;
            }
        }
    };
    settle(&rows, &mut height);
    for sweep in 0..6 {
        let rightwards = sweep % 2 == 0;
        let order: Vec<usize> = if rightwards {
            (0..columns).collect()
        } else {
            (0..columns).rev().collect()
        };
        for at in order {
            let mut wanted: Vec<(f64, usize)> = rows[at]
                .iter()
                .map(|&cell| {
                    let near: Vec<f64> = near[cell]
                        .iter()
                        .filter(|&&other| (column[other] < at) == rightwards && column[other] != at)
                        .map(|&other| height[other])
                        .collect();
                    let middle = if near.is_empty() {
                        height[cell]
                    } else {
                        near.iter().sum::<f64>() / near.len() as f64
                    };
                    (middle, cell)
                })
                .collect();
            wanted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            rows[at] = wanted.into_iter().map(|(_, cell)| cell).collect();
            for (place, &cell) in rows[at].iter().enumerate() {
                height[cell] = (place as f64 + 0.5) / rows[at].len() as f64;
            }
        }
    }

    let step = H + GAP_Y;
    let tallest = rows.iter().map(Vec::len).max().unwrap_or(0) as f64 * step;
    let mut spots = vec![(0.0, 0.0); count];
    for (at, row) in rows.iter().enumerate() {
        let top = (tallest - row.len() as f64 * step) / 2.0;
        for (place, &cell) in row.iter().enumerate() {
            spots[cell] = (at as f64 * (W + GAP_X), top + place as f64 * step);
        }
    }
    let alone: Vec<usize> = (0..count).filter(|&at| !linked[at]).collect();
    let across = columns.max(4);
    let top = if columns == 0 { 0.0 } else { tallest + 48.0 };
    for (place, &cell) in alone.iter().enumerate() {
        spots[cell] = (
            (place % across) as f64 * (W + 24.0),
            top + (place / across) as f64 * step,
        );
    }
    spots
}

/// One file: its own cell and its nodes in the middle, who uses them on the left, what
/// they use on the right, and under those the names no recorded file holds.
pub fn symbols(file: &FileDetail) -> Scene {
    type Side<'a> = BTreeMap<(&'a str, Option<&'a str>), Vec<(usize, &'a Link)>>;
    // The middle cells: 0 is the file itself, for the edges no node of it owns.
    let own = file.path.as_str();
    let cell_of = |name: &str| file.nodes.iter().position(|node| node.name == name);
    let mut uses: Side = BTreeMap::new();
    let mut users: Side = BTreeMap::new();
    let mut unresolved: BTreeMap<&str, Vec<(usize, &Link)>> = BTreeMap::new();
    let mut tallies: BTreeMap<(usize, usize, Shape), Tally> = BTreeMap::new();
    let mut loops = vec![0u32; file.nodes.len() + 1];

    let leaving = std::iter::once((0, &file.out)).chain(
        file.nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (at + 1, &node.out)),
    );
    for (cell, links) in leaving {
        for link in links {
            match link.path.as_deref() {
                None => unresolved.entry(&link.to).or_default().push((cell, link)),
                Some(path) if path == own => {
                    // The file's own cell when the edge names the file, or a node the
                    // file does not have.
                    let to = link
                        .node
                        .as_deref()
                        .and_then(cell_of)
                        .map_or(0, |at| at + 1);
                    if to == cell {
                        loops[cell] += 1;
                    } else {
                        tallies
                            .entry((cell, to, Shape::Inner))
                            .or_default()
                            .add(&link.kind, link.stale);
                    }
                }
                Some(path) => uses
                    .entry((path, link.node.as_deref()))
                    .or_default()
                    .push((cell, link)),
            }
        }
    }
    let arriving = std::iter::once((0, &file.used_by)).chain(
        file.nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (at + 1, &node.used_by)),
    );
    for (cell, links) in arriving {
        for link in links {
            match link.path.as_deref() {
                // From inside the file: it is among the edges leaving, above.
                Some(path) if path != own => users
                    .entry((path, link.node.as_deref()))
                    .or_default()
                    .push((cell, link)),
                _ => {}
            }
        }
    }

    let step = H + GAP_Y;
    let middle = file.nodes.len() + 1;
    let right = uses.len() + unresolved.len();
    let gap = if uses.is_empty() || unresolved.is_empty() {
        0.0
    } else {
        20.0
    };
    let tallest = [
        middle as f64 * step,
        users.len() as f64 * step,
        right as f64 * step + gap,
    ]
    .into_iter()
    .fold(0.0, f64::max);
    let top = |count: usize, extra: f64| (tallest - count as f64 * step - extra) / 2.0;
    let (left_x, middle_x) = if users.is_empty() {
        (0.0, 0.0)
    } else {
        (0.0, W + GAP_X)
    };
    let right_x = middle_x + WIDE + GAP_X;

    let (name, folder) = split(own);
    let mut cells = Vec::with_capacity(middle + users.len() + right);
    cells.push(Cell {
        x: middle_x,
        y: top(middle, 0.0),
        w: WIDE,
        h: H,
        kind: Kind::File,
        target: Target::File(own.to_owned()),
        title: name.to_owned(),
        badge: "file".to_owned(),
        what: "file".to_owned(),
        sub: if file.summary.is_empty() {
            folder.to_owned()
        } else {
            file.summary.clone()
        },
        note: if file.summary.is_empty() && file.mark != Mark::Missing {
            "no summary".to_owned()
        } else {
            String::new()
        },
        tip: format!(
            "{own}\n{}",
            if file.summary.is_empty() {
                "No summary."
            } else {
                &file.summary
            }
        ),
        stale: file.mark == Mark::Stale,
        bare: file.summary.is_empty(),
        find: own.to_lowercase(),
    });
    for (at, node) in file.nodes.iter().enumerate() {
        let lines = match (node.line, node.end_line) {
            (Some(from), Some(to)) if to > from => format!(" · lines {from}–{to}"),
            (Some(line), _) => format!(" · line {line}"),
            _ => String::new(),
        };
        let bare = node.summary.trim().is_empty();
        let mut badge = node.kind.clone();
        if loops[at + 1] > 0 {
            badge.push_str(" ↻");
        }
        cells.push(Cell {
            x: middle_x,
            y: top(middle, 0.0) + (at + 1) as f64 * step,
            w: WIDE,
            h: H,
            kind: Kind::Node,
            target: Target::Node {
                path: own.to_owned(),
                name: node.name.clone(),
            },
            title: node.name.clone(),
            badge,
            what: node.kind.clone(),
            sub: node.summary.clone(),
            note: if bare {
                "no summary".to_owned()
            } else {
                String::new()
            },
            tip: format!(
                "{} ({}{lines}){}\n{}",
                node.name,
                node.kind,
                if loops[at + 1] > 0 {
                    " · uses itself"
                } else {
                    ""
                },
                if bare { "No summary." } else { &node.summary }
            ),
            stale: node.stale,
            bare,
            find: format!("{} {}", node.name, node.summary).to_lowercase(),
        });
    }
    let outside = |(path, node): (&str, Option<&str>), x: f64, y: f64| {
        let (name, folder) = split(path);
        Cell {
            x,
            y,
            w: W,
            h: H,
            kind: Kind::Outside,
            target: match node {
                Some(name) => Target::Node {
                    path: path.to_owned(),
                    name: name.to_owned(),
                },
                None => Target::File(path.to_owned()),
            },
            title: node.unwrap_or(name).to_owned(),
            badge: if node.is_some() { "" } else { "file" }.to_owned(),
            what: String::new(),
            sub: if node.is_some() { path } else { folder }.to_owned(),
            note: String::new(),
            tip: match node {
                Some(node) => format!("{node}\nin {path}"),
                None => path.to_owned(),
            },
            stale: false,
            bare: false,
            find: format!("{path} {}", node.unwrap_or_default()).to_lowercase(),
        }
    };
    for (at, (&key, links)) in users.iter().enumerate() {
        let from = cells.len();
        cells.push(outside(
            key,
            left_x,
            top(users.len(), 0.0) + at as f64 * step,
        ));
        for &(to, link) in links {
            tallies
                .entry((from, to, Shape::Across))
                .or_default()
                .add(&link.kind, link.stale);
        }
    }
    for (at, (&key, links)) in uses.iter().enumerate() {
        let to = cells.len();
        cells.push(outside(key, right_x, top(right, gap) + at as f64 * step));
        for &(from, link) in links {
            tallies
                .entry((from, to, Shape::Across))
                .or_default()
                .add(&link.kind, link.stale);
        }
    }
    for (at, (&name, links)) in unresolved.iter().enumerate() {
        let to = cells.len();
        cells.push(Cell {
            x: right_x,
            y: top(right, gap) + gap + (uses.len() + at) as f64 * step,
            w: W,
            h: H,
            kind: Kind::Unresolved,
            target: Target::Unresolved(name.to_owned()),
            title: name.to_owned(),
            badge: "?".to_owned(),
            what: String::new(),
            sub: "not in the graph".to_owned(),
            note: String::new(),
            tip: format!("{name}\nAn edge leads here, and no recorded file holds the name."),
            stale: false,
            bare: false,
            find: name.to_lowercase(),
        });
        for &(from, link) in links {
            tallies
                .entry((from, to, Shape::Across))
                .or_default()
                .add(&link.kind, link.stale);
        }
    }
    Scene {
        cells,
        lines: lines(tallies),
        ..Scene::default()
    }
    .measure()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Node};

    fn entry(path: &str, mark: Mark) -> Entry {
        Entry {
            path: path.into(),
            lines: 10,
            mark,
            nodes: 2,
            bare: 0,
        }
    }

    fn edge(path: &str, from: Option<&str>, kind: &str, to: Option<(&str, Option<&str>)>) -> Edge {
        Edge {
            path: path.into(),
            from: from.map(str::to_owned),
            kind: kind.into(),
            to: "written".into(),
            to_path: to.map(|(path, _)| path.to_owned()),
            to_node: to.and_then(|(_, node)| node.map(str::to_owned)),
            stale: false,
        }
    }

    /// The lines as `from → to` by what the cells stand for.
    fn drawn(scene: &Scene) -> Vec<(String, String, u32, Vec<String>)> {
        let name = |at: usize| match &scene.cells[at].target {
            Target::File(path) => path.clone(),
            Target::Folder(path) => format!("{path}/"),
            Target::Node { path, name } => format!("{path}#{name}"),
            Target::Unresolved(name) => format!("?{name}"),
        };
        scene
            .lines
            .iter()
            .map(|line| {
                (
                    name(line.from),
                    name(line.to),
                    line.count,
                    line.kinds.clone(),
                )
            })
            .collect()
    }

    #[test]
    fn every_stored_edge_between_files_is_on_one_line_with_its_direction() {
        let overview = Overview {
            files: vec![
                entry("a.rs", Mark::Described),
                entry("b.rs", Mark::Stale),
                entry("c.rs", Mark::Described),
                entry("d.rs", Mark::Described),
                entry("e.rs", Mark::Missing),
            ],
            ..Overview::default()
        };
        let edges = vec![
            edge("a.rs", Some("run"), "calls", Some(("b.rs", Some("load")))),
            edge("a.rs", Some("run"), "uses", Some(("b.rs", Some("Kind")))),
            edge("a.rs", Some("stop"), "calls", Some(("b.rs", Some("load")))),
            // An edge of the file itself, an import: it is a link like any other.
            edge("a.rs", None, "imports", Some(("c.rs", None))),
            edge("b.rs", Some("load"), "calls", Some(("c.rs", Some("read")))),
            // The circle closes: the link is kept and points back.
            edge("c.rs", Some("read"), "calls", Some(("a.rs", Some("run")))),
            edge("a.rs", Some("run"), "calls", None),
            edge("b.rs", Some("load"), "calls", Some(("b.rs", Some("load")))),
        ];
        let scene = files(&overview, &edges, &Files::default());
        assert_eq!(
            drawn(&scene),
            vec![
                (
                    "a.rs".into(),
                    "b.rs".into(),
                    3,
                    vec!["calls".to_owned(), "uses".to_owned()]
                ),
                ("a.rs".into(), "c.rs".into(), 1, vec!["imports".to_owned()]),
                ("b.rs".into(), "c.rs".into(), 1, vec!["calls".to_owned()]),
                ("c.rs".into(), "a.rs".into(), 1, vec!["calls".to_owned()]),
            ]
        );
        let cell = |path: &str| &scene.cells[scene.find(&Target::File(path.into())).unwrap()];
        // a, b and c reach each other round a circle: one column, and their lines run
        // around its right side. The file with no link is under them.
        assert!(cell("a.rs").x == cell("b.rs").x && cell("b.rs").x == cell("c.rs").x);
        assert!(scene.lines.iter().all(|line| line.shape == Shape::Inner));
        assert!(cell("d.rs").y > cell("a.rs").y.max(cell("b.rs").y).max(cell("c.rs").y));
        assert!(cell("b.rs").stale && !cell("a.rs").stale);
        assert_eq!(cell("a.rs").note, "1 not in graph");
        // Nothing is recorded about e.rs: it is shown only when asked for.
        assert_eq!(scene.find(&Target::File("e.rs".into())), None);
        let all = files(
            &overview,
            &edges,
            &Files {
                missing: true,
                ..Files::default()
            },
        );
        assert_eq!(
            all.cells[all.find(&Target::File("e.rs".into())).unwrap()].kind,
            Kind::Missing
        );
        assert_eq!(drawn(&all), drawn(&scene));
        // No two cells in one place.
        for (at, a) in all.cells.iter().enumerate() {
            for b in &all.cells[at + 1..] {
                assert!(
                    (a.x - b.x).abs() >= a.w || (a.y - b.y).abs() >= a.h,
                    "{} over {}",
                    a.title,
                    b.title
                );
            }
        }
    }

    #[test]
    fn an_end_the_overview_does_not_list_still_has_its_cell() {
        let overview = Overview {
            files: vec![entry("a.rs", Mark::Described)],
            ..Overview::default()
        };
        let edges = [edge("a.rs", None, "imports", Some(("gone.rs", None)))];
        let scene = files(&overview, &edges, &Files::default());
        assert_eq!(
            drawn(&scene),
            vec![(
                "a.rs".into(),
                "gone.rs".into(),
                1,
                vec!["imports".to_owned()]
            )]
        );
    }

    fn link(kind: &str, path: Option<&str>, node: Option<&str>) -> Link {
        Link {
            kind: kind.into(),
            to: node.unwrap_or("serde::x").into(),
            path: path.map(str::to_owned),
            node: node.map(str::to_owned),
            stale: false,
        }
    }

    fn node(name: &str, summary: &str, out: Vec<Link>, used_by: Vec<Link>) -> Node {
        Node {
            name: name.into(),
            kind: "function".into(),
            line: Some(1),
            end_line: Some(9),
            summary: summary.into(),
            tags: Vec::new(),
            stale: false,
            out,
            used_by,
        }
    }

    #[test]
    fn a_file_s_nodes_with_who_uses_them_and_what_they_use() {
        let file = FileDetail {
            path: "src/a.rs".into(),
            lines: 40,
            summary: "Runs things.".into(),
            mark: Mark::Described,
            nodes: vec![
                node(
                    "run",
                    "Runs it.",
                    vec![
                        link("calls", Some("src/a.rs"), Some("parse")),
                        // Itself: a mark, no line.
                        link("calls", Some("src/a.rs"), Some("run")),
                        // Twice to one node: one line, both kinds.
                        link("calls", Some("src/b.rs"), Some("load")),
                        link("uses", Some("src/b.rs"), Some("load")),
                        link("calls", None, None),
                    ],
                    vec![link("calls", Some("src/c.rs"), Some("main"))],
                ),
                node(
                    "parse",
                    "",
                    Vec::new(),
                    // The core lists the edge from `run` here too: it is drawn once.
                    vec![link("calls", Some("src/a.rs"), Some("run"))],
                ),
            ],
            // The file's own: an import of a file, and a file that imports it.
            out: vec![link("imports", Some("src/b.rs"), None)],
            used_by: vec![link("imports", Some("src/c.rs"), None)],
        };
        let scene = symbols(&file);
        assert_eq!(
            drawn(&scene),
            vec![
                (
                    "src/a.rs".into(),
                    "src/b.rs".into(),
                    1,
                    vec!["imports".to_owned()]
                ),
                (
                    "src/a.rs#run".into(),
                    "src/a.rs#parse".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "src/a.rs#run".into(),
                    "src/b.rs#load".into(),
                    2,
                    vec!["calls".to_owned(), "uses".to_owned()]
                ),
                (
                    "src/a.rs#run".into(),
                    "?serde::x".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "src/c.rs".into(),
                    "src/a.rs".into(),
                    1,
                    vec!["imports".to_owned()]
                ),
                (
                    "src/c.rs#main".into(),
                    "src/a.rs#run".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
            ]
        );
        let cell = |target: Target| &scene.cells[scene.find(&target).unwrap()];
        let at = |path: &str, name: &str| Target::Node {
            path: path.into(),
            name: name.into(),
        };
        let run = cell(at("src/a.rs", "run"));
        assert_eq!(run.badge, "function ↻");
        assert_eq!(run.sub, "Runs it.");
        // A node with no summary says so.
        let parse = cell(at("src/a.rs", "parse"));
        assert!(parse.bare);
        assert_eq!(parse.note, "no summary");
        // Who uses is on the left, what is used on the right.
        assert!(cell(at("src/c.rs", "main")).x < run.x);
        assert!(cell(at("src/b.rs", "load")).x > run.x);
        assert_eq!(
            cell(Target::Unresolved("serde::x".into())).kind,
            Kind::Unresolved
        );
        for line in &scene.lines {
            let (from, to) = (&scene.cells[line.from], &scene.cells[line.to]);
            match line.shape {
                Shape::Across => assert!(from.x + from.w < to.x),
                Shape::Inner => assert_eq!(from.x, to.x),
            }
        }
    }

    fn sorted<T: Ord>(mut list: Vec<T>) -> Vec<T> {
        list.sort();
        list
    }

    fn project() -> (Overview, Vec<Edge>) {
        let overview = Overview {
            files: vec![
                entry("main.rs", Mark::Described),
                entry("app/run.rs", Mark::Described),
                entry("app/stop.rs", Mark::Stale),
                entry("store/load.rs", Mark::Described),
                entry("store/disk/save.rs", Mark::Described),
                entry("util/fmt.rs", Mark::Missing),
            ],
            ..Overview::default()
        };
        let edges = vec![
            edge(
                "main.rs",
                Some("main"),
                "calls",
                Some(("app/run.rs", Some("run"))),
            ),
            edge(
                "app/run.rs",
                Some("run"),
                "calls",
                Some(("app/stop.rs", Some("stop"))),
            ),
            edge(
                "app/run.rs",
                Some("run"),
                "calls",
                Some(("store/load.rs", Some("load"))),
            ),
            edge(
                "app/stop.rs",
                Some("stop"),
                "calls",
                Some(("store/disk/save.rs", Some("save"))),
            ),
            // Back up: the store tells the app.
            edge(
                "store/load.rs",
                Some("load"),
                "calls",
                Some(("app/run.rs", Some("done"))),
            ),
            edge("store/disk/save.rs", Some("save"), "uses", None),
        ];
        (overview, edges)
    }

    #[test]
    fn a_folder_is_one_cell_with_its_files_links_added_up_until_it_is_opened() {
        let (overview, edges) = project();
        let grouped = Files {
            grouped: true,
            ..Files::default()
        };
        let scene = files(&overview, &edges, &grouped);
        assert_eq!(
            sorted(drawn(&scene)),
            vec![
                ("app/".into(), "store/".into(), 2, vec!["calls".to_owned()]),
                ("main.rs".into(), "app/".into(), 1, vec!["calls".to_owned()]),
                ("store/".into(), "app/".into(), 1, vec!["calls".to_owned()]),
            ]
        );
        let cell =
            |scene: &Scene, target: Target| scene.cells[scene.find(&target).unwrap()].clone();
        let app = cell(&scene, Target::Folder("app".into()));
        assert_eq!(app.kind, Kind::Folder);
        assert_eq!(app.badge, "2 files");
        // run → stop stays inside app/; one of its files is stale.
        assert!(
            app.stale && app.tip.contains("1 link stays inside"),
            "{}",
            app.tip
        );
        let store = cell(&scene, Target::Folder("store".into()));
        assert_eq!(store.note, "1 not in graph");
        // Nothing is recorded about util/fmt.rs: no folder for it.
        assert_eq!(scene.find(&Target::Folder("util".into())), None);

        // Opening store/ shows its file and its folder disk/, each with its own links.
        let open = BTreeSet::from(["store".to_owned()]);
        let opened = files(
            &overview,
            &edges,
            &Files {
                open: Some(&open),
                ..grouped
            },
        );
        assert_eq!(
            sorted(drawn(&opened)),
            vec![
                (
                    "app/".into(),
                    "store/disk/".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "app/".into(),
                    "store/load.rs".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                ("main.rs".into(), "app/".into(), 1, vec!["calls".to_owned()]),
                (
                    "store/load.rs".into(),
                    "app/".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
            ]
        );
        // The same edges, counted the same, whatever the grouping.
        let count = |scene: &Scene| scene.lines.iter().map(|line| line.count).sum::<u32>();
        let flat = files(&overview, &edges, &Files::default());
        let inside = |scene: &Scene| {
            scene
                .cells
                .iter()
                .map(|cell| {
                    cell.tip
                        .split_once(" inside")
                        .and_then(|(head, _)| {
                            head.rsplit('\n')
                                .next()?
                                .split(' ')
                                .next()?
                                .parse::<u32>()
                                .ok()
                        })
                        .unwrap_or(0)
                })
                .sum::<u32>()
        };
        for scene in [&scene, &opened, &flat] {
            assert_eq!(count(scene) + inside(scene), 5, "{:?}", drawn(scene));
        }
    }

    #[test]
    fn looking_into_a_folder_keeps_the_links_that_leave_it() {
        let (overview, edges) = project();
        let scene = files(
            &overview,
            &edges,
            &Files {
                grouped: true,
                within: Some("app"),
                ..Files::default()
            },
        );
        assert_eq!(
            sorted(drawn(&scene)),
            vec![
                (
                    "app/run.rs".into(),
                    "app/stop.rs".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "app/run.rs".into(),
                    "store/".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "app/stop.rs".into(),
                    "store/".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "main.rs".into(),
                    "app/run.rs".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
                (
                    "store/".into(),
                    "app/run.rs".into(),
                    1,
                    vec!["calls".to_owned()]
                ),
            ]
        );
        let kind = |target: Target| scene.cells[scene.find(&target).unwrap()].kind;
        assert_eq!(kind(Target::File("app/run.rs".into())), Kind::File);
        assert_eq!(kind(Target::Folder("store".into())), Kind::Outside);
        assert_eq!(kind(Target::File("main.rs".into())), Kind::Outside);
    }

    #[test]
    fn the_same_graph_is_drawn_the_same_whatever_order_it_came_in() {
        let (overview, edges) = project();
        let how = Files {
            missing: true,
            ..Files::default()
        };
        let first = files(&overview, &edges, &how);
        let mut turned = overview.clone();
        turned.files.reverse();
        let mut shuffled = edges.clone();
        shuffled.reverse();
        shuffled.swap(0, 2);
        assert_eq!(files(&turned, &shuffled, &how), first);
        // And again: nothing of a run is kept between two.
        assert_eq!(files(&overview, &edges, &how), first);
        // Who uses is left of what it uses; run.rs and load.rs use each other, so they
        // share a column and their lines run around it.
        for line in &first.lines {
            let (from, to) = (&first.cells[line.from], &first.cells[line.to]);
            let circle = [from.title.as_str(), to.title.as_str()]
                .iter()
                .all(|title| ["run.rs", "load.rs"].contains(title));
            assert_eq!(
                line.shape == Shape::Inner,
                circle,
                "{} → {}",
                from.title,
                to.title
            );
            if circle {
                assert_eq!(from.x, to.x);
            } else {
                assert!(from.x < to.x, "{} → {}", from.title, to.title);
            }
        }
    }

    #[test]
    fn a_folder_that_holds_all_there_is_is_opened() {
        let overview = Overview {
            files: vec![
                entry("crates/a/src/x.rs", Mark::Described),
                entry("crates/b/src/y.rs", Mark::Described),
            ],
            ..Overview::default()
        };
        let edges = [edge(
            "crates/a/src/x.rs",
            None,
            "uses",
            Some(("crates/b/src/y.rs", None)),
        )];
        let scene = files(
            &overview,
            &edges,
            &Files {
                grouped: true,
                ..Files::default()
            },
        );
        assert_eq!(
            drawn(&scene),
            vec![(
                "crates/a/".into(),
                "crates/b/".into(),
                1,
                vec!["uses".to_owned()]
            )]
        );
        assert_eq!(
            lone_folders(["a/b/c/x.rs", "a/b/d/y.rs"].into_iter()),
            BTreeSet::from(["a".to_owned(), "a/b".to_owned()])
        );
        assert!(lone_folders(["x.rs", "a/y.rs"].into_iter()).is_empty());
    }
}
