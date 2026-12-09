# pentacore-memory

PentaCore: what the [PentaCore](../../connectors/pentacore) connector's memory holds, in a
window of its own, and Clear database to start it empty.

1. Add the PentaCore connector under Customize, Connectors, Discover.
2. Install pentacore-memory from Plugins, Workshop, and switch it on. It asks to open its
   own window, where it acts as you, to run the PentaCore connector's program, and to
   write in `~/.pentacore`.
3. Press "PentaCore" in the rail. The window opens on the project it was pressed in.

macOS only for now, like Project Graph. Needs Dusk Code 0.80.1 or later: the first whose
plugins may run a release connector's program (`exec: [connector:pentacore]`) and write
in a folder of their own choosing (`write: [~/.pentacore]`). Without the connector the
window says it is not installed and how to add it.

## What it shows

- **Every project** and **this project** (PentaCore names a project after its folder):
  notes, entities (and their types), open goals, active steps and open questions with their
  titles, and the last checkpoint. These are what PentaCore's `resume` gives; it lists at
  most 30 of each, shown as "30+". PentaCore has no count per kind of note.
- **On disk**: where the memory is (`~/.pentacore`), each database file with its size,
  the embedding model's size, and when the database was last written.
- The connector's state as Dusk Code runs it (Running, Off, Starting, Failed).
- **Refresh** (⌘R) reads it all again.

## The working-memory skill

The plugin brings a skill, [`skills/working-memory`](skills/working-memory/SKILL.md). When
the plugin is switched on, Dusk Code copies it to `rules/skills/pentacore-memory/` and lists
it as `pentacore-memory/working-memory`, on like any other pack; switching the plugin off
takes it away (unless you edited it). `skills: {pentacore-memory/working-memory: false}` in
`config.yml` switches the skill off alone.

It tells the agent that PentaCore is where all its working memory goes, and that it must
not keep plans, TODOs, progress, findings or handoffs in markdown files (`NOTES.md`,
`PLAN.md`, `TODO.md` and the like): `resume` at the start, a goal with steps and a
checklist, every attempt (failed ones too), fact, decision and open question as a note when
it happens, `summarize` to close a step, `checkpoint` before stopping, `recall` before
investigating again. Files the user asks for and the repository's own documentation are
still written as files. Without the PentaCore connector the agent says so once and keeps
notes the usual way.

## Clear database

Asks first, in the window, saying what goes and what stays. Then it switches Dusk Code's
PentaCore off, waits for it to let go of the files, deletes `brain.db`, `brain.db-wal`,
`brain.db-shm`, `brain.sqlite` with its `-wal` and `-shm` (an old plain database PentaCore
would otherwise copy back in) and `brain.db.partial`, switches PentaCore on again and
shows the empty memory. `models/` (the embedding model) and anything else in the folder
stay. It cannot be undone; backups and snapshots of the folder keep their copies.

A PentaCore another program runs on the same folder, such as another agent's, keeps the
memory it has open until it restarts; the window says how many programs still held the
files.

## How it is made

`bin/pentacore-memory` is one program (`src/`), made as Project Graph's: it opens the
window with the system's web view, serves the page from inside itself under `dusk://app/`
and carries the page's requests to the core over its stdin and stdout. The page asks the
core for its MCP servers (`{"Catalog": "McpServers"}`) to learn whether PentaCore is there,
how it stands and where its program is, and switches it off and on for Clear
(`{"Settings": {"Switch": ...}}`).

PentaCore's database is encrypted with a key only its program holds, so the program reads
it: `src/memory.rs` copies `brain.db` and its log into the temporary folder, starts the
connector's program on the copy (`PENTACORE_HOME`), and asks it over MCP as an agent
would, `resume` for every project and for this one. The memory in use is never opened by
this plugin.

The page (`ui/`) is Rust, Leptos compiled to WebAssembly by `build.rs`; its look is
Project Graph's stylesheet with `web/memory.css` on top.

    cargo test -p pentacore-memory -p pentacore-memory-ui
    PENTACORE_TEST_BINARY=/path/to/pentacore cargo test -p pentacore-memory

The second runs the real program in a home of its own: it writes a memory, reads it,
clears it and reads it empty.

The crates the program and the page are built from are named, with their licenses, in
`licenses/Third-party-notices.txt`.
