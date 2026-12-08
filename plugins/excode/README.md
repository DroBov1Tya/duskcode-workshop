# excode

ExCode: a whole other desktop interface for Dusk Code. A rail of icons and your projects
with their threads on the left, one centred conversation, a card of what the thread
changed and made, and a rounded message box with the model, the reasoning effort and the
permissions under your hand. Light and dark, after the system. The look follows OpenAI's
Codex desktop app.

1. Install excode from Plugins, Workshop, and switch it on. It asks to open its own
   window, where it acts as you. It asks for nothing more: no terminal, no saving of
   files, no MCP settings.
2. Choose it in Settings → Appearance → Interface. The app starts again in ExCode.
3. To go back, choose "Use the native interface" in ExCode's Settings, or start the app
   with `--native`.

macOS only for now.

## What it does

- The rail: a new thread, the outputs, the plugins, a menu of the rest; at its foot a
  ring of how full the open chat's context is (it turns amber near the point where the
  chat compacts itself and red at it), which opens the context's details (percent and
  tokens used, the bar, the auto-compact point, what each part takes) and, below them,
  the provider's own limits (rate and plan windows, and when each empties), and the
  settings.
- The list: a new chat, search by title, only the threads at work, waiting or unread;
  projects with their threads (at work, unread, waiting for a yes, on a branch of their
  own), add a project from a folder, then the recent threads in no project. Back and
  forward through the threads you opened. Drag its edge to resize it.
- The thread: your messages and the answers as Markdown with code blocks, written as
  they come; one line that says what the turn does now; steps that open to show the
  command and its output, or what an edit changed as a diff; the finished work folded
  under "Worked for …", and a copy button under the answer. Rename or archive it from
  the "…" menu.
- The marks by the list's wall, halfway down the conversation: a short line for each of
  your messages, the ones on screen brighter, a window of them around where you are when
  there are more than fit. Pointing at them swells the nearest and its neighbours like a
  lens and shows, in a card beside it, the start of that message and of its answer; a
  click scrolls the thread to the message.
- The card beside it: the thread's folder and branch with the lines it changed (a click
  shows every diff), the files it made since it started, and the agents it asked, each
  with its own mark and name. A click on one opens the Subagents tab beside the
  conversation, which narrows: that agent's own thread, its model and effort, a way back
  to the list and a close button; drag its edge to resize it.
- Links in orange with a mark of where they go: a page, or a file that opens in your
  editor or the file manager.
- What waits for you, over the message box: a request for a yes (deny, once, for the
  session), a question with its options, messages sent while a turn runs.
- The message box: text, PNG and JPEG pictures (chosen or pasted), send and stop, and
  the thread's approval mode, and one chip for the model and its effort: it opens the
  model's name over a slider of effort levels, and from there the models, by provider,
  each provider folding away.
- Plugins: what is installed here, then what the Workshop's sources offer, by kind,
  searched, ordered, a shelf at a time. Installing and switching on are in the native
  window, which the page opens. The outputs, each opened to be read.

Everything that moves does so briefly: a press gives a little, menus, popovers, sheets,
the card and the tab ease in and out, and all of it stands still when the system asks
for less motion.

Not here, on purpose or not yet: terminals, Git and file panels, plans, voice,
installing from the Workshop and switching plugins on (an interface is not let do
these), hiding of keys in a chat's text, and colouring of code.

## How it is made

`bin/excode` is one program: it opens the window with the system's web view, serves the
page from inside itself under `dusk://app/`, and carries the page's requests to the core
over its stdin and stdout, as "Interfaces" in Dusk Code's `docs/plugins.md` says. It
opens no port and reaches no address; links and the way back to the native window go
through the app (host lines). The look, the thread last shown, the folded projects and
providers, whether the sidebar and the card show and how wide the columns were dragged
are kept in `excode.json` in the plugin's data folder.

The program is `crates/interface-kit` of this repository, which the Workshop's other
interfaces share; `src/main.rs` names it. The page is Rust too (`ui/`, Leptos), compiled
to WebAssembly: ExCode's own frame, list and card are in `ui/src`, its look in
`web/excode.css`; the conversation, the message box's parts, the sheets and the state
behind them are `crates/interface-ui`. `build.rs` builds the page with the program and
writes its bindings with the library of `wasm-bindgen`, so there is nothing to install
but the target:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p excode
```

To try it without the desktop app, put `plugin.yml` and the program as `bin/excode` in
`rules/plugins/excode` of a Dusk Code config folder, switch it on, and run Dusk Code's
`cargo run -p dusk_server --example interface -- excode`.

## Licenses

MIT License, see `LICENSE`. The Rust crates the program and its page are built from are
listed with their licenses in `licenses/Third-party-notices.txt`.
