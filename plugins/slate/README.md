# slate

Slate: a whole other desktop interface for Dusk Code. Your projects and their threads in
a list on the left, one centred conversation, and a rounded message box with the model,
the reasoning effort and the permissions under your hand. Light and dark, after the system.

1. Install slate from Plugins, Workshop, and switch it on. It asks to open its own
   window, where it acts as you. It asks for nothing more: no terminal, no saving of
   files, no MCP settings.
2. Choose it in Settings → Appearance → Interface. The app starts again in Slate.
3. To go back, choose "Use the native interface" in Slate's Settings, or start the app
   with `--native`.

macOS only for now.

## What it does

- The list: a new thread, search by title, projects with their threads (at work, unread,
  waiting for a yes), add a project from a folder, settings.
- The thread: your messages and the answers as Markdown with code blocks, written as
  they come; one line that says what the turn does now; steps that open to show the
  command and its output, or what an edit changed as a diff; the finished work folded
  under "Worked for …".
- What waits for you, over the message box: a request for a yes (deny, once, for the
  session), a question with its options, messages sent while a turn runs.
- The message box: text, PNG and JPEG pictures (chosen or pasted), send and stop, and
  the thread's approval mode, model and reasoning effort.

Not here, on purpose or not yet: terminals, Git and file panels, plans, teams and agents'
own threads, archive and rename, voice, the store, hiding of keys in a chat's text, and
colouring of code.

## How it is made

`bin/slate` is one program (`src/`): it opens the window with the system's web view,
serves the page from inside itself under `dusk://app/`, and carries the page's requests
to the core over its stdin and stdout, as "Interfaces" in Dusk Code's `docs/plugins.md`
says. It opens no port and reaches no address; links and the way back to the native
window go through the app (host lines). The look, the thread last shown and the folded
projects are kept in `slate.json` in the plugin's data folder.

The page is Rust too (`ui/`, Leptos), compiled to WebAssembly, with one style sheet
(`web/slate.css`). `build.rs` builds it with the program and writes its bindings with
the library of `wasm-bindgen`, so there is nothing to install but the target:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p slate
```

To try it without the desktop app, put `plugin.yml` and the program as `bin/slate` in
`rules/plugins/slate` of a Dusk Code config folder, switch it on, and run Dusk Code's
`cargo run -p dusk_server --example interface -- slate`.

## Licenses

MIT License, see `LICENSE`. The Rust crates the program and its page are built from are
listed with their licenses in `licenses/Third-party-notices.txt`, packed beside the
program and shown in the window under Settings, About.
