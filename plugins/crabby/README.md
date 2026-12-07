# crabby

Crabby: a whole other desktop interface for Dusk Code. Your projects and their threads
on the left in warm greys, one centred conversation whose finished steps fold into a
line that says what was done, a one-line message box, and a panel of the thread's
environment: its folders and branch, the instructions and memory it reads, how full its
context is, the MCP servers, the files it made and what it changed. Light and dark,
after the system. The look follows Anthropic's Claude desktop app.

1. Install crabby from Plugins, Workshop, and switch it on. It asks to open its own
   window, where it acts as you. It asks for nothing more: no terminal, no saving of
   files, no MCP settings.
2. Choose it in Settings → Appearance → Interface. The app starts again in Crabby.
3. To go back, choose "Use the native interface" in Crabby's Settings, or start the app
   with `--native`.

macOS only for now.

## What it does

- The list: a new thread, search by title, add a project from a folder, the outputs,
  the plugins, a menu of the rest; projects with their threads (at work, unread,
  waiting for a yes, on a branch of their own); the settings at the bottom. Back and
  forward through the threads you opened.
- The thread: your messages and the answers as Markdown with code blocks, written as
  they come; one line that says what the turn does now; steps that open to show the
  command and its output, or what an edit changed as a diff; the finished work folded
  under a line such as "Ran 2 commands, read a file", and a copy button under the
  answer. Rename or archive it from the menu by its title.
- The panel: the thread's folder (and its worktree), branch, instructions and memory
  files, the share of the model's context in use, the MCP servers and how each stands,
  the files it made since it started, and the lines it changed, each diff a click away.
- What waits for you, over the message box: a request for a yes (deny, once, for the
  session), a question with its options, messages sent while a turn runs.
- The message box: text, PNG and JPEG pictures (chosen or pasted), send and stop; the
  model, reasoning effort and approval mode under it.
- The plugins as Dusk Code lists them, and the outputs, each opened to be read.

Not here, on purpose or not yet: terminals, Git and file panels, plans, agents' own
threads, voice, the store, switching plugins on or connecting MCP servers, hiding of
keys in a chat's text, and colouring of code.

## How it is made

`bin/crabby` is one program: it opens the window with the system's web view, serves the
page from inside itself under `dusk://app/`, and carries the page's requests to the core
over its stdin and stdout, as "Interfaces" in Dusk Code's `docs/plugins.md` says. It
opens no port and reaches no address; links and the way back to the native window go
through the app (host lines). The look, the thread last shown, the folded projects and
whether the sidebar and the panel show are kept in `crabby.json` in the plugin's data
folder.

The program is `crates/interface-kit` of this repository, which the Workshop's other
interfaces share; `src/main.rs` names it. The page is Rust too (`ui/`, Leptos), compiled
to WebAssembly: Crabby's own list, panel and message box layout are in `ui/src`, its
look in `web/crabby.css`; the conversation, the message box's parts, the sheets and the
state behind them are `crates/interface-ui`. `build.rs` builds the page with the program
and writes its bindings with the library of `wasm-bindgen`, so there is nothing to
install but the target:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p crabby
```

To try it without the desktop app, put `plugin.yml` and the program as `bin/crabby` in
`rules/plugins/crabby` of a Dusk Code config folder, switch it on, and run Dusk Code's
`cargo run -p dusk_server --example interface -- crabby`.

## Licenses

MIT License, see `LICENSE`. The Rust crates the program and its page are built from are
listed with their licenses in `licenses/Third-party-notices.txt`.
