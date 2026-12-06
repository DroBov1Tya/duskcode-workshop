# project-graph

Project Graph: the graph of a Dusk Code project in a window of its own. What the agents
recorded about the project (a summary of every file, its functions and types with a
summary each, and what uses what) drawn as files and the links between them, and as one
file with who uses its functions and what they use.

1. Install project-graph from Plugins, Workshop, and switch it on. It asks to open its
   own window, where it acts as you; it asks for nothing more.
2. Press "Project Graph" in the rail of a project's chat. The window opens on that
   project. Pressed outside a project, it asks which one.

macOS only for now. Needs a Dusk Code with protocol 48 or later (the first after 0.79):
the graph's page left the app with that version and lives here.

## What it shows

- **Files.** Every described file is a cell; an arrow runs from the file that uses to the
  file that is used (caller to callee, user to used), one arrow for a pair of files
  however many edges are stored between them, with their number on it and their kinds in
  its tooltip. The layout is layered: files that use stand left of the files they use,
  files that reach each other round a circle share a column and their arrows run around
  its right side, an arrow that passes a column bows over it, and files with no link
  stand in rows underneath. The same graph is always drawn the same way. A stale file
  (changed since it was described) is yellow with a dot and its arrows are dashed; a
  file says how many of its nodes have no summary and how many of its edges lead to
  names no recorded file holds. "Not described" also draws the files nothing is
  recorded about.
- **Folders.** With "Folders" on (from the start in a project of more than 60 files) a
  folder is one cell with its files' links added up; double-click it, or "Open" in its
  side, to draw what it holds in its place, "Fold all" to close them again. "Whole
  project" looks into one folder: its files, and the cells they are linked with outside
  it. Far out, the second lines and then every word give way to the tooltips, and a
  large graph is drawn only around what is in sight.
- **Symbols.** One file: its own cell and its nodes (functions, methods, types, traits,
  impls, enums, constants) in the middle, each with its summary as a second line; on the
  left who uses them, on the right what they use, grouped by file. An edge of the file
  itself (an import) leaves the file's cell. A name an edge leads to that no recorded
  file holds has a dashed cell of its own under "not in the graph". Links inside the file
  run around the right side; a node that uses itself is marked ↻.
- **The side.** A picked file: its summary, what it uses and what uses it, and every
  node inside with its summary. A picked node: its summary, kind, lines and tags, what it
  uses and who uses it. A file or a node recorded without a summary says "no summary".
  A click on any of them goes there.
- **Search and filters.** Typing dims what does not hold the text; Enter asks Dusk Code,
  which also looks in the summaries. "Stale only" dims what did not change; in a file,
  "Every kind" shows one kind of node in full.
- **Moving.** Drag, or scroll with two fingers; pinch or scroll with ⌘ to zoom about the
  pointer; Fit; double-click a file to look inside it. The lines are drawn in the same
  layer as the cells, so they stay on them at every zoom.

## Describe project, Update stale

The two buttons start a describe run in Dusk Code's core, in the background: no chat is
opened and nothing is written into one. The bar shows what the run does (the files
described so far, the stale ones, the time, the model), has Stop, and says how the run
ended, with a bar of the files described of all of them; the buttons wait while a run is
under way; the graph is read again while it runs and when it ends. "Describe this file" in a
file's side does one file. The run belongs to the core, so it goes on when this window is
closed and is shown again when it is opened; it ends with the core.

## How it is made

`bin/project-graph` is one program (`src/`): it opens the window with the system's web
view, serves the page from inside itself under `dusk://app/`, and carries the page's
requests to the core over its stdin and stdout, as "A window of the plugin's own" in Dusk
Code's `docs/plugins.md` says. It opens no port and reaches no address.

The page (`ui/`) is Rust: Leptos compiled to WebAssembly by `build.rs` while the program
is built, so `cargo build -p project-graph` is the whole build and needs only the
`wasm32-unknown-unknown` target of the toolchain. `web/graph.css` is the one stylesheet;
there is no hand-written JavaScript. What is drawn is plain Rust with tests that run
without a browser: `ui/src/scene.rs` places the cells and decides the lines,
`ui/src/draw.rs` writes them as SVG.

    cargo test -p project-graph-ui

To try the window without the desktop app, Dusk Code's `cargo run -p dusk_server
--example window -- project-graph graph <data directory> <project folder>` opens it over
a core of its own, with the plugin installed under `<data directory>/config/rules/plugins`.

The crates the program and the page are built from are named, with their licenses, in
`licenses/Third-party-notices.txt`.
