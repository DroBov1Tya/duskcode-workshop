//! The side: what is picked, in words. A file with its summary and its nodes, each with
//! its own; a node with its summary, who uses it and what it uses; what a search found.

use std::collections::{BTreeMap, BTreeSet};

use leptos::prelude::*;

use crate::{
    app::{self, App, Mode},
    model::{Entry, FileDetail, Hit, Link, Mark, Node, split},
    scene::Target,
};

/// An end of an edge: the file, the node in it, and the name as written when no file
/// holds it.
type End = (Option<String>, Option<String>, String);

pub fn view(app: App) -> impl IntoView {
    view! {
        <aside class="panel">
            {move || match (app.hits.get(), app.picked.get()) {
                (Some(hits), _) => found(app, hits).into_any(),
                (None, None) => about(app).into_any(),
                (None, Some(Target::Unresolved(name))) => view! {
                    <h2 class="name">{name}</h2>
                    <p class="chips"><span class="chip unresolved">"not in the graph"</span></p>
                    <p class="text">
                        "An edge leads to this name, and no recorded file holds it: a library, \
                         a file not described yet, or a name written another way."
                    </p>
                }.into_any(),
                (None, Some(Target::File(path))) => file(app, path).into_any(),
                (None, Some(Target::Folder(path))) => folder(app, path).into_any(),
                (None, Some(Target::Node { path, name })) => node(app, path, name).into_any(),
            }}
        </aside>
    }
}

fn about(app: App) -> impl IntoView {
    let bare = move || {
        app.overview.with(|overview| {
            overview.as_ref().map_or(0, |overview| {
                overview.files.iter().map(|file| file.bare).sum::<u32>()
            })
        })
    };
    view! {
        <h2 class="name">"Project Graph"</h2>
        <p class="text">
            "What the agents recorded about this project: a summary of every file, its \
             functions and types with a summary each, and what uses what."
        </p>
        <p class="text">
            "An arrow points from what uses to what is used, calls to what is called; a \
             number on it is how many edges it stands for. Pick a cell to read about it; \
             double-click a folder to open it and a file to look inside."
        </p>
        {move || (bare() > 0).then(|| view! {
            <p class="text warn">
                {format!("{} recorded without a summary. ", plural(bare(), "node is", "nodes are"))}
                "“Update stale” describes them."
            </p>
        })}
    }
}

/// A folder drawn as one cell: what is in it, and the ways into it.
fn folder(app: App, path: String) -> impl IntoView {
    let (name, parent) = split(&path);
    let (name, parent) = (format!("{name}/"), parent.to_owned());
    let prefix = format!("{path}/");
    let files: Vec<Entry> = app.overview.with(|overview| {
        overview
            .iter()
            .flat_map(|overview| &overview.files)
            .filter(|file| file.path.starts_with(&prefix))
            .cloned()
            .collect()
    });
    let count = |mark: Mark| files.iter().filter(|file| file.mark == mark).count();
    let (stale, missing) = (count(Mark::Stale), count(Mark::Missing));
    let bare: u32 = files.iter().map(|file| file.bare).sum();
    let (open_path, into_path, fold_path, describe_path) =
        (path.clone(), path.clone(), path.clone(), path.clone());
    let opened = move || app.open.with(|open| open.contains(&fold_path));
    view! {
        <h2 class="name">{name}</h2>
        <div class="path">{parent}</div>
        <p class="chips">
            <span class="chip">{plural(files.len() as u32, "file", "files")}</span>
            {(stale > 0).then(|| view! { <span class="chip stale">{format!("{stale} stale")}</span> })}
            {(missing > 0).then(|| view! { <span class="chip bare">{format!("{missing} not described")}</span> })}
            {(bare > 0).then(|| view! { <span class="chip bare">{format!("{bare} nodes without a summary")}</span> })}
        </p>
        <p class="acts">
            {move || if opened() {
                let path = open_path.clone();
                view! {
                    <button class="small" on:click=move |_| app::fold(app, &path)>"Fold"</button>
                }.into_any()
            } else {
                let path = open_path.clone();
                view! {
                    <button class="small" title="Draw its files and folders in place of it" on:click=move |_| {
                        app.grouped.set(true);
                        app::unfold(app, path.clone());
                    }>"Open"</button>
                }.into_any()
            }}
            <button
                class="small"
                title="Draw only this folder and what it is linked with"
                on:click=move |_| {
                    app.within.set(into_path.clone());
                    app.picked.set(None);
                    app.refit();
                }
            >"Look into"</button>
            <button
                class="small"
                title="Describe this folder's files again, in the background"
                disabled=move || app.running()
                on:click=move |_| app::describe(app, Some(describe_path.clone()))
            >"Describe"</button>
        </p>
        <h3>{format!("Files ({})", files.len())}</h3>
        <ul class="list">
            {files.into_iter().map(|file| {
                let target = Target::File(file.path.clone());
                let shown = file.path.strip_prefix(&prefix).unwrap_or(&file.path).to_owned();
                let mark = match file.mark {
                    Mark::Described => String::new(),
                    Mark::Stale => "stale".to_owned(),
                    Mark::Missing => "not described".to_owned(),
                };
                view! {
                    <li class:stale=file.mark == Mark::Stale on:click=move |_| app::go(app, target.clone())>
                        <div class="line"><b>{shown}</b><span class="kind">{mark}</span></div>
                        <div class="sub">{format!("{} · {}", plural(file.nodes, "node", "nodes"), plural(file.lines as u32, "line", "lines"))}</div>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

fn plural(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn found(app: App, hits: Vec<Hit>) -> impl IntoView {
    let count = hits.len();
    view! {
        <div class="row">
            <h3>{format!("Found {count}")}</h3>
            <button class="small" on:click=move |_| app.hits.set(None)>"Close"</button>
        </div>
        {(count == 0).then(|| view! { <p class="text dimmed">"Nothing holds this text."</p> })}
        <ul class="list">
            {hits.into_iter().map(|hit| {
                let target = match &hit.node {
                    Some(name) => Target::Node { path: hit.path.clone(), name: name.clone() },
                    None => Target::File(hit.path.clone()),
                };
                let title = hit.node.clone().unwrap_or_else(|| split(&hit.path).0.to_owned());
                view! {
                    <li on:click=move |_| app::inside(app, target.clone())>
                        <div class="line"><b>{title}</b><span class="kind">{hit.kind}</span></div>
                        <div class="sub">{hit.path}</div>
                        <div class="sum">{summary(&hit.summary)}</div>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

/// A summary, or the mark of one that is not there.
fn summary(text: &str) -> AnyView {
    if text.trim().is_empty() {
        view! { <span class="chip bare">"no summary"</span> }.into_any()
    } else {
        text.to_owned().into_any()
    }
}

/// The file in focus, when it is the one at `path`.
fn detail(app: App, path: &str) -> Option<FileDetail> {
    app.detail.with(|detail| {
        detail
            .as_ref()
            .filter(|detail| detail.path == path)
            .cloned()
    })
}

fn file(app: App, path: String) -> impl IntoView {
    let (name, folder) = split(&path);
    let (name, folder) = (name.to_owned(), folder.to_owned());
    let Some(file) = detail(app, &path) else {
        return view! {
            <h2 class="name">{name}</h2>
            <div class="path">{folder}</div>
            <p class="text dimmed">"Nothing is recorded about this file."</p>
        }
        .into_any();
    };
    let every = || {
        file.out
            .iter()
            .chain(file.nodes.iter().flat_map(|node| &node.out))
    };
    let uses: BTreeSet<String> = every()
        .filter_map(|link| link.path.clone())
        .filter(|other| *other != path)
        .collect();
    let unresolved: BTreeSet<String> = every()
        .filter(|link| link.path.is_none())
        .map(|link| link.to.clone())
        .collect();
    let users: BTreeSet<String> = file
        .used_by
        .iter()
        .chain(file.nodes.iter().flat_map(|node| &node.used_by))
        .filter_map(|link| link.path.clone())
        .filter(|other| *other != path)
        .collect();
    let files = move |title: &'static str, paths: BTreeSet<String>| {
        (!paths.is_empty()).then(|| {
            view! {
                <h3>{format!("{title} ({})", paths.len())}</h3>
                <ul class="list">
                    {paths.into_iter().map(|other| {
                        let (name, folder) = split(&other);
                        let (name, folder) = (name.to_owned(), folder.to_owned());
                        view! {
                            <li on:click=move |_| app::go(app, Target::File(other.clone()))>
                                <div class="line"><b>{name}</b></div>
                                <div class="sub">{folder}</div>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            }
        })
    };
    let bare = file
        .nodes
        .iter()
        .filter(|node| node.summary.trim().is_empty())
        .count();
    let (inside_path, describe_path, own) = (path.clone(), path.clone(), path.clone());
    view! {
        <h2 class="name">{name}</h2>
        <div class="path">{folder}</div>
        <p class="chips">
            {match file.mark {
                Mark::Described => view! { <span class="chip">"described"</span> }.into_any(),
                Mark::Stale => view! { <span class="chip stale">"stale"</span> }.into_any(),
                Mark::Missing => view! { <span class="chip bare">"not described"</span> }.into_any(),
            }}
            <span class="chip">{format!("{} lines", file.lines)}</span>
            {(bare > 0).then(|| view! {
                <span class="chip bare">{format!("{bare} without a summary")}</span>
            })}
        </p>
        <p class="text">{summary(&file.summary)}</p>
        <p class="acts">
            {move || (app.mode.get() == Mode::Files).then(|| {
                let path = inside_path.clone();
                view! {
                    <button class="small" on:click=move |_| app::inside(app, Target::File(path.clone()))>
                        "Look inside"
                    </button>
                }
            })}
            <button
                class="small"
                title="Describe this file again, in the background"
                disabled=move || app.running()
                on:click=move |_| app::describe(app, Some(describe_path.clone()))
            >"Describe this file"</button>
        </p>
        {files("Uses", uses)}
        {files("Used by", users)}
        {(!unresolved.is_empty()).then(|| view! {
            <h3>{format!("Not in the graph ({})", unresolved.len())}</h3>
            <ul class="list plain">
                {unresolved.into_iter().map(|name| view! { <li><div class="line unresolved">{name}</div></li> }).collect_view()}
            </ul>
        })}
        <h3>{format!("Inside ({})", file.nodes.len())}</h3>
        <ul class="list">
            {file.nodes.into_iter().map(|node| {
                let target = Target::Node { path: own.clone(), name: node.name.clone() };
                view! {
                    <li class:stale=node.stale on:click=move |_| app::inside(app, target.clone())>
                        <div class="line"><b>{node.name}</b><span class="kind">{node.kind}</span></div>
                        <div class="sum">{summary(&node.summary)}</div>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
    .into_any()
}

fn node(app: App, path: String, name: String) -> impl IntoView {
    let found: Option<Node> =
        detail(app, &path).and_then(|file| file.nodes.into_iter().find(|node| node.name == name));
    let Some(node) = found else {
        return view! {
            <h2 class="name">{name}</h2>
            <div class="path">{path}</div>
            <p class="text dimmed">"The file's record has no node of this name."</p>
        }
        .into_any();
    };
    let lines = match (node.line, node.end_line) {
        (Some(from), Some(to)) if to > from => Some(format!("lines {from}–{to}")),
        (Some(line), _) => Some(format!("line {line}")),
        _ => None,
    };
    let bare = node.summary.trim().is_empty();
    let file_target = Target::File(path.clone());
    // One row for each end, however many edges lead there.
    let ends = move |title: &'static str, links: Vec<Link>, out: bool| {
        let mut rows: BTreeMap<End, BTreeSet<String>> = BTreeMap::new();
        for link in links {
            // A name no file holds is told by how it was written.
            let text = if link.path.is_none() {
                link.to
            } else {
                String::new()
            };
            rows.entry((link.path, link.node, text))
                .or_default()
                .insert(link.kind);
        }
        view! {
            <h3>{format!("{title} ({})", rows.len())}</h3>
            {rows.is_empty().then(|| view! {
                <p class="text dimmed">{if out { "Nothing is recorded." } else { "Nobody, as far as the graph knows." }}</p>
            })}
            <ul class="list">
                {rows.into_iter().map(|((path, node, text), kinds)| {
                    let kinds = kinds.into_iter().collect::<Vec<_>>().join(", ");
                    match path {
                        None => view! {
                            <li on:click=move |_| app::go(app, Target::Unresolved(text.clone()))>
                                <div class="line unresolved"><b>{text.clone()}</b><span class="kind">{kinds}</span></div>
                                <div class="sub">"not in the graph"</div>
                            </li>
                        }.into_any(),
                        Some(path) => {
                            let title = node.clone().unwrap_or_else(|| split(&path).0.to_owned());
                            let target = match node {
                                Some(name) => Target::Node { path: path.clone(), name },
                                None => Target::File(path.clone()),
                            };
                            view! {
                                <li on:click=move |_| app::go(app, target.clone())>
                                    <div class="line"><b>{title}</b><span class="kind">{kinds}</span></div>
                                    <div class="sub">{path}</div>
                                </li>
                            }.into_any()
                        }
                    }
                }).collect_view()}
            </ul>
        }
    };
    view! {
        <h2 class="name">{node.name}</h2>
        <div class="path link" on:click=move |_| app::go(app, file_target.clone())>{path}</div>
        <p class="chips">
            <span class="chip">{node.kind}</span>
            {lines.map(|lines| view! { <span class="chip">{lines}</span> })}
            {node.stale.then(|| view! { <span class="chip stale">"stale"</span> })}
            {node.tags.into_iter().map(|tag| view! { <span class="chip tag">{tag}</span> }).collect_view()}
        </p>
        <p class="text">{summary(&node.summary)}</p>
        {bare.then(|| view! {
            <p class="text dimmed">"“Update stale” describes the nodes that have no summary."</p>
        })}
        {ends("Uses", node.out, true)}
        {ends("Used by", node.used_by, false)}
    }
    .into_any()
}
