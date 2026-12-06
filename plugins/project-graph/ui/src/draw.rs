//! A scene as SVG text. The page puts it into one group that is moved and scaled as a
//! whole, so a line stays on its cells at every zoom. Every text of the graph is escaped
//! here; a cell carries its number in the scene as `data-id` for the click.

use std::fmt::Write;

use crate::scene::{Cell, Kind, Line, Scene, Shape, Target};

/// How the scene is looked at.
#[derive(Default)]
pub struct Look<'a> {
    /// The cell that is picked: its lines stand out and the others fade.
    pub picked: Option<&'a Target>,
    /// Cells whose name or summary does not hold this are dimmed.
    pub query: &'a str,
    pub only_stale: bool,
    /// Nodes of another kind are dimmed; empty for every kind.
    pub kind: &'a str,
    /// Only what lies in this part of the scene is written (left, top, right, bottom):
    /// a large graph keeps to what can be seen.
    pub within: Option<(f64, f64, f64, f64)>,
}

/// The arrowheads, one for each colour a line may have.
const HEADS: &str = "<defs>\
    <marker id=\"head\" class=\"head\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" \
    markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0.8L10 5L0 9.2z\"/></marker>\
    <marker id=\"head-hot\" class=\"head hot\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" \
    markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0.8L10 5L0 9.2z\"/></marker>\
    <marker id=\"head-faint\" class=\"head faint\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" \
    markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0.8L10 5L0 9.2z\"/></marker>\
    </defs>";

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 <= b.2 && b.0 <= a.2 && a.1 <= b.3 && b.1 <= a.3
}

pub fn svg(scene: &Scene, look: &Look) -> String {
    let query = look.query.trim().to_lowercase();
    let dim: Vec<bool> = scene
        .cells
        .iter()
        .map(|cell| {
            (!query.is_empty() && !cell.find.contains(&query))
                || (look.only_stale && !cell.stale)
                || (!look.kind.is_empty() && cell.kind == Kind::Node && cell.what != look.kind)
        })
        .collect();
    let seen: Vec<bool> = scene
        .cells
        .iter()
        .map(|cell| {
            look.within.is_none_or(|within| {
                overlaps(within, (cell.x, cell.y, cell.x + cell.w, cell.y + cell.h))
            })
        })
        .collect();
    let picked = look.picked.and_then(|target| scene.find(target));
    let mut near = vec![false; scene.cells.len()];
    if let Some(picked) = picked {
        for line in &scene.lines {
            if line.from == picked {
                near[line.to] = true;
            }
            if line.to == picked {
                near[line.from] = true;
            }
        }
    }
    let mut out = String::with_capacity(scene.cells.len() * 420 + scene.lines.len() * 260);
    out.push_str(HEADS);
    let curves: Vec<[(f64, f64); 4]> = scene.lines.iter().map(|line| curve(scene, line)).collect();
    let shown: Vec<bool> = curves
        .iter()
        .map(|points| {
            look.within
                .is_none_or(|within| overlaps(within, bounds(points)))
        })
        .collect();
    // The lines first: a cell is drawn over a line that passes behind it.
    for ((line, points), _) in scene
        .lines
        .iter()
        .zip(&curves)
        .zip(&shown)
        .filter(|(_, shown)| **shown)
    {
        let hot = picked.is_some_and(|at| line.from == at || line.to == at);
        let faint = !hot && (picked.is_some() || dim[line.from] || dim[line.to]);
        draw_line(&mut out, scene, line, points, hot, faint);
    }
    for (at, cell) in scene.cells.iter().enumerate().filter(|(at, _)| seen[*at]) {
        draw_cell(&mut out, at, cell, picked == Some(at), near[at], dim[at]);
    }
    // How many edges a line stands for, over everything.
    for ((line, points), _) in scene
        .lines
        .iter()
        .zip(&curves)
        .zip(&shown)
        .filter(|(_, shown)| **shown)
    {
        if line.count > 1 {
            let hot = picked.is_some_and(|at| line.from == at || line.to == at);
            let faint = !hot && (picked.is_some() || dim[line.from] || dim[line.to]);
            draw_count(&mut out, line.count, middle(points), hot, faint);
        }
    }
    out
}

/// Where a line leaves `from` and where its arrow touches `to`, as `curve` draws it.
pub fn ends(from: &Cell, to: &Cell, shape: Shape) -> ((f64, f64), (f64, f64)) {
    let [start, _, _, end] = route(from, to, shape);
    (start, end)
}

/// The line as a cubic curve: its start, two pulls and its end.
pub fn curve(scene: &Scene, line: &Line) -> [(f64, f64); 4] {
    route(&scene.cells[line.from], &scene.cells[line.to], line.shape)
}

/// A line that goes right to the next column runs straight from side to side. One that
/// passes columns bows over them, and one that points back (a circle closing) runs under
/// the cells, from the bottom of one to the bottom of the other, so that neither is drawn
/// through the cells between its ends.
fn route(from: &Cell, to: &Cell, shape: Shape) -> [(f64, f64); 4] {
    match shape {
        // Two cells of one column, around their right side: out a little under the middle
        // and in a little over it, so that two cells that use each other show two lines.
        Shape::Inner => {
            let (sx, sy) = (from.x + from.w, from.y + from.h / 2.0 + 8.0);
            let (tx, ty) = (to.x + to.w, to.y + to.h / 2.0 - 8.0);
            // A line down reaches further out than one up, so that two cells that use
            // each other show two arcs with their counts apart.
            let dy = (ty - sy).abs();
            let reach = if ty > sy {
                (44.0 + dy * 0.16).min(110.0)
            } else {
                (16.0 + dy * 0.08).min(60.0)
            };
            [(sx, sy), (sx + reach, sy), (tx + reach, ty), (tx, ty)]
        }
        Shape::Across if to.x >= from.x + from.w + 24.0 => {
            let (sx, sy) = (from.x + from.w, from.y + from.h / 2.0);
            let (tx, ty) = (to.x, to.y + to.h / 2.0);
            let gap = tx - sx;
            let reach = gap / 2.0;
            // Past the next column: over the cells between.
            let bow = if gap > from.w * 1.5 {
                (from.h + gap * 0.08).min(170.0)
            } else {
                0.0
            };
            [
                (sx, sy),
                (sx + reach, sy - bow),
                (tx - reach, ty - bow),
                (tx, ty),
            ]
        }
        Shape::Across => {
            let (sx, sy) = (from.x + from.w / 2.0 + 12.0, from.y + from.h);
            let (tx, ty) = (to.x + to.w / 2.0 - 12.0, to.y + to.h);
            let bow = (from.h + (tx - sx).abs() * 0.08).min(170.0);
            [
                (sx, sy),
                (sx, sy.max(ty) + bow),
                (tx, sy.max(ty) + bow),
                (tx, ty),
            ]
        }
    }
}

/// A box the curve stays in.
fn bounds(points: &[(f64, f64); 4]) -> (f64, f64, f64, f64) {
    points.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(left, top, right, bottom), &(x, y)| {
            (left.min(x), top.min(y), right.max(x), bottom.max(y))
        },
    )
}

/// The point halfway along the curve.
fn middle(points: &[(f64, f64); 4]) -> (f64, f64) {
    let [a, b, c, d] = points;
    (
        (a.0 + 3.0 * b.0 + 3.0 * c.0 + d.0) / 8.0,
        (a.1 + 3.0 * b.1 + 3.0 * c.1 + d.1) / 8.0,
    )
}

fn draw_line(
    out: &mut String,
    scene: &Scene,
    line: &Line,
    points: &[(f64, f64); 4],
    hot: bool,
    faint: bool,
) {
    let (from, to) = (&scene.cells[line.from], &scene.cells[line.to]);
    let [(sx, sy), (ax, ay), (bx, by), (tx, ty)] = *points;
    let mut class = String::from("line");
    for (on, name) in [
        (hot, " hot"),
        (faint, " faint"),
        (line.stale, " stale"),
        (line.shape == Shape::Inner, " inner"),
    ] {
        if on {
            class.push_str(name);
        }
    }
    let head = if hot {
        "head-hot"
    } else if faint {
        "head-faint"
    } else {
        "head"
    };
    let _ = write!(
        out,
        "<path class=\"{class}\" d=\"M{sx:.1} {sy:.1}C{ax:.1} {ay:.1} {bx:.1} {by:.1} {tx:.1} {ty:.1}\" \
         marker-end=\"url(#{head})\"><title>{} → {}: {}{}{}</title></path>",
        escape(&from.title),
        escape(&to.title),
        escape(&line.kinds.join(", ")),
        if line.count > 1 {
            format!(" ({} edges)", line.count)
        } else {
            String::new()
        },
        if line.stale { " · stale" } else { "" },
    );
}

fn draw_count(out: &mut String, count: u32, (x, y): (f64, f64), hot: bool, faint: bool) {
    let text = count.to_string();
    let w = 10.0 + text.len() as f64 * 6.6;
    let class = if hot {
        "count hot"
    } else if faint {
        "count faint"
    } else {
        "count"
    };
    let _ = write!(
        out,
        "<g class=\"{class}\" transform=\"translate({x:.1} {y:.1})\"><rect x=\"{:.1}\" y=\"-8\" \
         width=\"{w:.1}\" height=\"16\" rx=\"8\"/><text y=\"4\" text-anchor=\"middle\">{text}</text></g>",
        -w / 2.0,
    );
}

fn draw_cell(out: &mut String, at: usize, cell: &Cell, picked: bool, near: bool, dim: bool) {
    let mut class = String::from(match cell.kind {
        Kind::File => "cell file",
        Kind::Missing => "cell missing",
        Kind::Folder => "cell folder",
        Kind::Node => "cell node",
        Kind::Outside => "cell outside",
        Kind::Unresolved => "cell unresolved",
    });
    for (on, name) in [
        (cell.stale, " stale"),
        (cell.bare, " bare"),
        (picked, " picked"),
        (near, " near"),
        (dim, " dim"),
    ] {
        if on {
            class.push_str(name);
        }
    }
    let inner = cell.w - 24.0;
    let title_room =
        inner - width(&cell.badge, 6.6) - if cell.badge.is_empty() { 0.0 } else { 10.0 };
    // A note takes at most most of the line; the second line has the rest.
    let note = head(&cell.note, inner * 0.7, 6.0);
    let sub_room = inner - width(&note, 6.0) - if note.is_empty() { 0.0 } else { 10.0 };
    // A path keeps its end, a summary its start.
    let sub = match cell.kind {
        Kind::Node | Kind::Unresolved => head(&cell.sub, sub_room, 6.0),
        Kind::File if cell.badge == "file" => head(&cell.sub, sub_room, 6.0),
        _ => tail(&cell.sub, sub_room, 6.0),
    };
    let _ = write!(
        out,
        "<g class=\"{class}\" data-id=\"{at}\" transform=\"translate({:.1} {:.1})\">\
         <title>{}</title><rect width=\"{:.0}\" height=\"{:.0}\" rx=\"9\"/>",
        cell.x,
        cell.y,
        escape(&cell.tip),
        cell.w,
        cell.h,
    );
    if cell.stale {
        let _ = write!(
            out,
            "<circle class=\"dot\" cx=\"{:.0}\" cy=\"0\" r=\"4.5\"/>",
            cell.w - 12.0
        );
    }
    let _ = write!(
        out,
        "<text class=\"t\" x=\"12\" y=\"19\">{}</text>",
        escape(&head(&cell.title, title_room, 7.4))
    );
    if !cell.badge.is_empty() {
        let _ = write!(
            out,
            "<text class=\"b\" x=\"{:.0}\" y=\"19\" text-anchor=\"end\">{}</text>",
            cell.w - 12.0,
            escape(&cell.badge)
        );
    }
    if !sub.is_empty() {
        let _ = write!(
            out,
            "<text class=\"s\" x=\"12\" y=\"36\">{}</text>",
            escape(&sub)
        );
    }
    if !note.is_empty() {
        let _ = write!(
            out,
            "<text class=\"n\" x=\"{:.0}\" y=\"36\" text-anchor=\"end\">{}</text>",
            cell.w - 12.0,
            escape(&note)
        );
    }
    out.push_str("</g>");
}

fn width(text: &str, each: f64) -> f64 {
    text.chars().count() as f64 * each
}

/// The start of `text` that fits `room` at `each` a letter.
fn head(text: &str, room: f64, each: f64) -> String {
    let line = text.lines().next().unwrap_or_default();
    let fits = (room / each).floor().max(1.0) as usize;
    if line.chars().count() <= fits {
        return line.to_owned();
    }
    let mut cut: String = line.chars().take(fits.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// The end of `text` that fits.
fn tail(text: &str, room: f64, each: f64) -> String {
    let fits = (room / each).floor().max(1.0) as usize;
    let count = text.chars().count();
    if count <= fits {
        return text.to_owned();
    }
    let mut cut = String::from("…");
    cut.extend(text.chars().skip(count - fits.saturating_sub(1)));
    cut
}

/// Text of the graph as text of the document.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // Nothing a document does not hold.
            letter if letter.is_control() && letter != '\n' => out.push(' '),
            letter => out.push(letter),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Edge, Entry, Mark, Overview},
        scene::{Files, files},
    };

    fn scene() -> Scene {
        let entry = |path: &str| Entry {
            path: path.into(),
            lines: 1,
            mark: Mark::Described,
            nodes: 1,
            bare: 0,
        };
        let overview = Overview {
            files: vec![entry("a.rs"), entry("b.rs"), entry("<script>.rs")],
            ..Overview::default()
        };
        let edge = |path: &str, to: &str| Edge {
            path: path.into(),
            from: None,
            kind: "imports".into(),
            to: to.into(),
            to_path: Some(to.into()),
            to_node: None,
            stale: false,
        };
        files(
            &overview,
            &[edge("a.rs", "b.rs"), edge("b.rs", "<script>.rs")],
            &Files::default(),
        )
    }

    #[test]
    fn a_line_leaves_its_cell_and_its_arrow_touches_the_other() {
        let scene = scene();
        let text = svg(&scene, &Look::default());
        for line in &scene.lines {
            let (from, to) = (&scene.cells[line.from], &scene.cells[line.to]);
            // Forward to the next column: from the right side to the left side.
            assert!(to.x > from.x + from.w);
            let start = format!("d=\"M{:.1} {:.1}C", from.x + from.w, from.y + from.h / 2.0);
            let end = format!(" {:.1} {:.1}\" marker-end=", to.x, to.y + to.h / 2.0);
            assert!(text.contains(&start), "{start} in {text}");
            assert!(text.contains(&end), "{end} in {text}");
        }
        assert_eq!(
            text.matches("<path class=\"line").count(),
            scene.lines.len()
        );
        assert_eq!(text.matches("<g class=\"cell").count(), scene.cells.len());
    }

    #[test]
    fn the_graph_s_text_is_text_and_a_pick_stands_out() {
        let scene = scene();
        let picked = Target::File("b.rs".into());
        let text = svg(
            &scene,
            &Look {
                picked: Some(&picked),
                query: "A.RS",
                ..Look::default()
            },
        );
        assert!(!text.contains("<script>"));
        assert!(text.contains("&lt;script&gt;.rs"));
        assert!(text.contains("cell file picked"));
        // Both lines touch b.rs.
        assert_eq!(text.matches("class=\"line hot\"").count(), 2);
        assert_eq!(text.matches("marker-end=\"url(#head-hot)\"").count(), 2);
        // Only a.rs holds the query.
        assert_eq!(text.matches(" dim\"").count(), 2);
    }

    #[test]
    fn long_text_is_cut_to_the_cell() {
        assert_eq!(head("abcdefgh", 30.0, 6.0), "abcd…");
        assert_eq!(tail("src/client/serve", 36.0, 6.0), "…serve");
        assert_eq!(head("one\ntwo", 300.0, 6.0), "one");
    }

    #[test]
    fn a_line_of_many_edges_says_how_many_and_what_is_out_of_sight_is_not_written() {
        let entry = |path: &str| Entry {
            path: path.into(),
            lines: 1,
            mark: Mark::Described,
            nodes: 1,
            bare: 0,
        };
        let overview = Overview {
            files: vec![entry("a.rs"), entry("b.rs"), entry("c.rs")],
            ..Overview::default()
        };
        let edge = |from: &str, to: &str| Edge {
            path: "a.rs".into(),
            from: Some(from.into()),
            kind: "calls".into(),
            to: to.into(),
            to_path: Some(to.into()),
            to_node: None,
            stale: false,
        };
        let scene = files(
            &overview,
            &[
                edge("x", "b.rs"),
                edge("y", "b.rs"),
                edge("z", "b.rs"),
                edge("x", "c.rs"),
            ],
            &Files::default(),
        );
        let text = svg(&scene, &Look::default());
        assert_eq!(text.matches("<g class=\"count\"").count(), 1);
        assert!(text.contains(">3</text></g>"));
        assert!(text.contains("a.rs → b.rs: calls (3 edges)"));

        // Only a.rs is in sight: the lines leaving it are kept, the other cells are not.
        let a = &scene.cells[scene.find(&Target::File("a.rs".into())).unwrap()];
        let sight = Look {
            within: Some((a.x - 10.0, a.y - 10.0, a.x + a.w + 10.0, a.y + a.h + 10.0)),
            ..Look::default()
        };
        let culled = svg(&scene, &sight);
        assert_eq!(culled.matches("<g class=\"cell").count(), 1);
        assert_eq!(culled.matches("<path class=\"line").count(), 2);
        // Far away, nothing.
        let away = Look {
            within: Some((-9000.0, -9000.0, -8000.0, -8000.0)),
            ..Look::default()
        };
        assert!(!svg(&scene, &away).contains("<g class=\"cell"));
    }

    #[test]
    fn a_filter_by_kind_dims_the_other_nodes_only() {
        let mut scene = scene();
        scene.cells[0].kind = Kind::Node;
        scene.cells[0].what = "function".into();
        scene.cells[1].kind = Kind::Node;
        scene.cells[1].what = "type".into();
        let text = svg(
            &scene,
            &Look {
                kind: "function",
                ..Look::default()
            },
        );
        assert_eq!(text.matches(" dim\"").count(), 1);
        assert!(text.contains("cell node dim\" data-id=\"1\""));
    }

    /// Points along the curve.
    fn along(points: &[(f64, f64); 4]) -> Vec<(f64, f64)> {
        let [a, b, c, d] = points;
        (1..40)
            .map(|step| {
                let t = f64::from(step) / 40.0;
                let u = 1.0 - t;
                let mix = |a: f64, b: f64, c: f64, d: f64| {
                    u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                };
                (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
            })
            .collect()
    }

    #[test]
    fn no_line_runs_through_a_cell_it_does_not_join() {
        // A row: a uses b, c and d; d uses a back. Every line starts on the same height.
        let entry = |path: &str| Entry {
            path: path.into(),
            lines: 1,
            mark: Mark::Described,
            nodes: 1,
            bare: 0,
        };
        let overview = Overview {
            files: ["a.rs", "b.rs", "c.rs", "d.rs"].map(entry).to_vec(),
            ..Overview::default()
        };
        let edge = |from: &str, to: &str| Edge {
            path: from.into(),
            from: None,
            kind: "calls".into(),
            to: to.into(),
            to_path: Some(to.into()),
            to_node: None,
            stale: false,
        };
        let edges = [
            edge("a.rs", "b.rs"),
            edge("b.rs", "c.rs"),
            edge("c.rs", "d.rs"),
            edge("a.rs", "c.rs"),
            edge("a.rs", "d.rs"),
            edge("d.rs", "b.rs"),
            edge("c.rs", "a.rs"),
        ];
        // Once with the lines back (a circle: one column), once without (four columns,
        // lines that pass columns).
        let circle = files(&overview, &edges, &Files::default());
        let chain = files(&overview, &edges[..5], &Files::default());
        assert_eq!(circle.lines.len(), edges.len());
        let mut columns: Vec<i64> = chain.cells.iter().map(|cell| cell.x as i64).collect();
        columns.dedup();
        assert_eq!(columns.len(), 4);
        for scene in [circle, chain] {
            for line in &scene.lines {
                let points = curve(&scene, line);
                for (at, cell) in scene.cells.iter().enumerate() {
                    if at == line.from || at == line.to {
                        continue;
                    }
                    for (x, y) in along(&points) {
                        let inside = x > cell.x + 1.0
                            && x < cell.x + cell.w - 1.0
                            && y > cell.y + 1.0
                            && y < cell.y + cell.h - 1.0;
                        assert!(
                            !inside,
                            "{} → {} runs through {}",
                            scene.cells[line.from].title, scene.cells[line.to].title, cell.title
                        );
                    }
                }
                // And its arrow touches the cell it points at, on its edge.
                let to = &scene.cells[line.to];
                let (x, y) = points[3];
                let on_edge = (x >= to.x - 0.01 && x <= to.x + to.w + 0.01)
                    && (y >= to.y - 0.01 && y <= to.y + to.h + 0.01)
                    && (x == to.x || x == to.x + to.w || y == to.y || y == to.y + to.h);
                assert!(on_edge, "{} ends at {x} {y}", to.title);
                let from = &scene.cells[line.from];
                let (x, y) = points[0];
                assert!(
                    x == from.x + from.w || y == from.y + from.h,
                    "{} starts at {x} {y}",
                    from.title
                );
            }
        }
    }
}
