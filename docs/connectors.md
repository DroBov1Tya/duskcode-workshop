# Submitting a connector

A connector is an MCP server that duskcode adds to the user's connectors in one click, from
Customize, Connectors, Discover. It has no package and nothing is built: the listing says
where the server is (an `https` address), which pinned package starts it (`npx` or
`uvx`) or which pinned release binary runs it (Official only), how it signs in, and the
names of the secrets the user fills in. duskcode writes it
into the config exactly as the MCP settings would, after a confirmation that shows all of
that; removing it removes the server.

A connector is a pull request like any other item. The maintainer checks the endpoint
against the service's own documentation and signs the next list.

## What qualifies

- The service's **own** server, documented on the service's own site, or a reference
  server of the Model Context Protocol project. Community servers for a service that has
  none of its own are not listed here; say so in the pull request if you think one should
  be, with who runs it.
- A remote server speaks **Streamable HTTP** (duskcode does not speak the older SSE
  transport) at an `https` address on a public host.
- Signing in is either none, a **key** the user pastes into the server's settings, or
  **OAuth** with dynamic client registration (the MCP authorization spec): duskcode
  registers itself on the first sign-in. A server that only accepts clients registered
  in advance by the vendor (an allowlist, a client ID the user must create) does not work
  with one click; leave it out.
- A local server starts with `npx -y <package>@<version>` or `uvx <package>===<version>` (`===`, so no padded or local version matches):
  one exact version, never `latest` or a range. It runs on the user's computer with their
  rights, so the Workshop lists it only signed (Official or Verified); duskcode refuses a
  local connector from any other source.
- A local server can also be one binary from a GitHub release, pinned to one tag with the
  SHA-256 of every archive ([A release binary](#a-release-binary)). Only the owner's own
  servers, with the Official badge, are listed this way.

## The files

`connectors/<name>/connector.yml`, and nothing else in that folder:

```yaml
name: linear                 # the service's name, a-z, 0-9 and -; the MCP server's name
version: 1.0.0               # raise it whenever anything below changes
description: "Find, create and update the issues of a Linear workspace. Linear's own
  server; you sign in with your Linear account. Not affiliated with or endorsed by Linear."
server:
  url: https://mcp.linear.app/mcp   # or command + args for a local server
  auth: oauth                # none, oauth or key
  docs: https://linear.app/docs/mcp # the service's own page about its server
  run_by: vendor             # vendor: the service runs or publishes it; community: anybody else
  reaches: the issues, projects and comments of the Linear workspace you allow
```

A local one:

```yaml
server:
  command: npx               # npx or uvx
  args: ["-y", "@playwright/mcp@0.0.86"]   # flags, the pinned package, then its own args
  auth: none
```

A release binary (Official only, [below](#a-release-binary)):

```yaml
server:
  release:
    repository: DroBov1Tya/PentaCore   # owner/name on github.com
    tag: v0.8.0                        # one exact tag, never latest
    assets:                            # one per platform, keyed by Rust target triple
      aarch64-apple-darwin:
        file: pentacore-0.8.0-aarch64-apple-darwin.tar.gz   # the release's file name
        sha256: a4ce78ecddb88b91ba9c8bb4df42fb492295a07bab3ff6e2a47a156bf326d7ee
        binary: pentacore-0.8.0-aarch64-apple-darwin/pentacore   # its path in the archive
  args: []                             # the binary's own arguments, if any
  auth: none
```

With a key, name the headers (remote) or environment variables (local) the user fills in;
never a value. duskcode adds such a server switched off, with those fields empty, until the
user puts the key in its settings:

```yaml
  auth: key
  secrets: [Authorization]
```

And its line in `catalog.yml`, under `connectors:`:

```yaml
connectors:
  linear:
    author: Linear                       # who runs or publishes the server
    license: LicenseRef-vendor-terms     # or the SPDX license of an open-source server
    source: https://linear.app/docs/mcp  # where the facts above come from
    categories: [productivity, coding]
    tags: [issues, projects]
```

`LicenseRef-vendor-terms` is for a hosted service: nothing of it is copied here and the
service's own terms apply. A local server names its package's license.

## A release binary

For a server that ships as one program per platform rather than as an npm or PyPI package.
It runs on the user's computer with their rights, built by somebody else's workflow, so it
is listed only as the owner's own work: an item of the signed official list whose author is
the Workshop's owner, with the Official badge. duskcode refuses `release` from a Verified
item, a mirror (docs/mirrors.md), another repository's list or any other source, and
`scripts/check-index.py` refuses a list that carries one any other way.

- `repository` is `owner/name` on github.com, and `tag` one exact release tag
  (`v1.2.3`, `1.2.3`, `v1.2.3-rc.1`), never `latest`. A pre-release is fine: the tag is
  pinned, not looked up.
- `assets` names, for each platform the release builds, its Rust target triple
  (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`,
  `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`) and:
  - `file`: the archive's name in the release, a plain `.tar.gz` or `.zip` name;
  - `sha256`: its SHA-256, 64 lowercase hex digits. Download every archive yourself and
    hash it (`shasum -a 256`); a `SHA256SUMS` beside it in the release is a cross-check,
    not the source;
  - `binary`: the path of the program inside the archive, parts joined by `/` (an archive
    whose zip tool wrote `\` is read as `/`), no `.` or `..`, ending in `.exe` exactly on
    Windows.
  A platform left out is refused on that platform, with a message that says so.
- `args` are the binary's own arguments; `auth` is `none` or `key` with the environment
  variables the user fills in, as for any local server.

What duskcode does on add, after a confirmation that shows the repository, the tag, this
platform's archive, its SHA-256 (short) and size, and that it runs on this computer with
the user's rights: it downloads only
`https://github.com/<repository>/releases/download/<tag>/<file>`, following redirects to
GitHub's release asset hosts only, with a size cap and a timeout; checks the SHA-256 before
it opens the archive; unpacks it with no absolute path, no `..`, no link and a cap on
entries and size, into its own folder for that connector and tag
(`<data>/connectors/<name>/<tag>/`); marks the binary executable (and on macOS clears the
quarantine flag of that file only); and writes the MCP config with the binary's absolute
path. Nothing from the listing reaches a shell. Removing the connector removes the folder;
a new tag is a new version of the connector and a new folder.

`scripts/check-index.py site/index.json --fetch <name>` downloads each archive the list
pins and checks its SHA-256 and that the binary is a file in it; CI runs it weekly with the
rest of `--fetch`.

## Names and covers

A connector is the one kind of item named for somebody else's product: its name is the
service it connects to, since that is what it is and the agent's tools carry it
(`linear__create_issue`). Nothing else changes: the description says it is the service's
own server and ends with "Not affiliated with or endorsed by <author>."; the cover is
duskcode's own drawing and names what the service is for ("Issues & cycles"), never the
service, with no logo, mark, colours or trade dress of it. Add the cover to
`scripts/make-covers.py` and render it (`scripts/render-covers.sh`).

## Checks

`scripts/check-index.py --repo .` checks every connector as duskcode's reader does: the
address is `https` on a named public host, a package is pinned, a release names a GitHub
repository, one exact tag and a known platform, file, SHA-256 and binary path for each
archive (and only for an Official item), secrets are plain names, OAuth only for a remote
server, a key with one to four secrets. `scripts/publish.py` puts
each connector in the list as `kind: connector` with its `server`; a duskcode older than
connectors leaves such entries out and reads the rest of the list.
