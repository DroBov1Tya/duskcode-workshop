# compact

Compact by fuad00: a whole other desktop interface for Dusk Code. Chats,
files, Git, a terminal and usage in one compact window, in place of the app's own.

1. Install compact from Plugins, Workshop, and switch it on. It asks to open its own
   window where it acts as you, to run commands in your own shell (the terminal panel),
   to write files in your projects and to change the text of your MCP servers: with the
   terminal it is fully trusted.
2. Choose it in Settings → Appearance → Interface. The app starts again in Compact.
3. To go back, choose Native in Compact's Settings → Appearance, or start the app with
   `--native`.

macOS only for now.

## How it is made

`bin/compact` is one program (`src/`): it opens the window with the system's web view,
serves the page (`web/`) from inside itself under `dusk://app/`, and carries the page's
requests to the core over its stdin and stdout, as "Interfaces" in Dusk Code's
`docs/plugins.md` says. It opens no port and reaches no address. Pictures, PDFs, links
and "show in Finder" go through the app (host lines), since the program is sandboxed.
Preferences, layout and unsent drafts are kept in `ui.json` in the plugin's data folder.

```sh
cargo build -p compact                 # the program
node --test plugins/compact/tests/*    # the page's tests
```

To try it without the desktop app, put `plugin.yml` and the program as `bin/compact` in
`rules/plugins/compact` of a Dusk Code config folder, switch it on, and run Dusk Code's
`cargo run -p dusk_server --example interface -- compact`.

## Credit and licenses

fuad00 wrote the Compact interface for Dusk Code; Duskcode adapted it to the
interface-plugin platform (the program in `src/`). It is listed as fuad00's work, so its
badge is Verified. See `NOTICE.md` for where it comes from (Microsoft FreeHand's frontend,
MIT) and the third-party work inside it (`licenses/`).
MIT License.
