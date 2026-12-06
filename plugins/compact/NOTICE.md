# Compact

Compact is a desktop interface for Dusk Code. **fuad00** is the author of the Compact
interface: he wrote it for Dusk Code (pull request 61, `feat/duskcode-workbench`), where it
shipped in release 0.79.0 as an optional window of the desktop app. It moved here, to the
Workshop, as a plugin; his commits came with it and keep his name in this repository's
history. Duskcode adapted it to the interface-plugin platform: it wrote the plugin's
program (`src/`), which replaced the loopback server and the desktop app's window code that
Compact used inside Dusk Code, and maintains the plugin here. The Workshop lists Compact as
fuad00's work, under the Verified badge.

Copyright (c) 2026 fuad00 and Duskcode. MIT License, see `LICENSE`.

## Where it comes from

The interface is adapted from the frontend of Microsoft FreeHand, MIT License,
Copyright (c) Microsoft Corporation: `licenses/interface-MIT.txt`. What changed from it:
the page speaks Dusk Code's client protocol (`web/dusk-*.js`) instead of FreeHand's
service, and carries Dusk Code's name, marks and settings.

## Third-party work inside it

Listed in full, with each license text, in `licenses/Third-party-notices.txt`:

- Model icons: `@lobehub/icons-static-svg` (Copyright (c) 2023 LobeHub) and the
  `models.dev` catalog (Copyright (c) 2025 models.dev), MIT: `licenses/model-icons.LICENSE`.
  Brand icons remain the trademarks of their owners and only identify models.
- File icons: `@pierre/trees`, Apache-2.0, and three Lucide icons, ISC:
  `licenses/file-icons.LICENSE`.
- Code hosting marks in `web/md.js`: Simple Icons, CC0-1.0.

The same notices are shown in the window under Settings, About, and are packed beside the
program in `licenses/`.
