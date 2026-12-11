"""The rules a Workshop repository must meet before its list is built: this one, or any
repository laid out the same way (docs/external-repositories.md). Shared by publish.py
and check-index.py; the size caps are the ones duskcode's reader applies
(projects/core/src/plugins/store/{pack,content,unpack}.rs).

A problem is a line of text; nothing here stops at the first one."""

import pathlib
import re
import stat

import yaml

import pictures

# The clients a plugin names in `clients`: the desktop app, the terminal and the browser.
CLIENTS = ("gui", "tui", "web")
# The fixed list an item's `categories` are picked from.
CATEGORIES = ("coding", "review", "testing", "security", "research", "writing", "data", "devops",
              "design", "productivity", "devices", "communication")
MAX_CATEGORIES = 3
# The Workshop's own categories, in the order the page shows them: an item's one primary
# `category`, beside its `categories`, which are its topics. A released duskcode (0.80)
# takes any word in `category` but refuses the whole signed list over a topic outside
# CATEGORIES, so the taxonomy lives in `category` and the topics stay the fixed list.
TAXONOMY = (
    ("interface", "Interfaces"),
    ("appearance", "Appearance"),
    ("providers", "Providers"),
    ("coding", "Coding"),
    ("work", "Work and teams"),
    ("cloud", "Cloud and data"),
    ("research", "Docs and research"),
    ("safety", "Safety"),
    ("automation", "Automation"),
    ("devices", "Devices"),
    ("gpu", "GPU and ML"),
    ("design", "Design and media"),
)
TAXONOMY_SLUGS = tuple(slug for slug, _ in TAXONOMY)
MAX_TAGS = 8
# Who the `official` badge is for: the owner of the official Workshop. Anybody else's work
# is `verified` there, and a list of another repository never earns either by saying so.
# duskcode shows both as Verified; the author line says whose work it is.
# "Duskcode" is the canonical name; "duskcode" stays for items written before it.
OWNERS = ("Duskcode", "duskcode", "DroBov1Tya")
# Licenses that let the text be copied here with attribution.
LICENSES = ("MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "MPL-2.0",
            "CC-BY-4.0", "CC0-1.0", "Unlicense")
# Company and product names an item's name and title never carry: the item is not theirs to
# brand, whoever wrote it. The author field is where a company is named, and a product's
# name may sit in a description. Checked only in a pack's name and title and a plugin's name:
# a connector, and a plugin that brings a service's models (the `provider` contract), is
# named for the service it connects to, which is a fact, not a brand.
COMPANIES = ("anthropic", "claude", "openai", "chatgpt", "gpt", "codex", "nvidia", "microsoft",
             "copilot", "google", "gemini", "amazon", "aws", "apple", "meta", "hermes", "nous")
UNAFFILIATED = "not affiliated with or endorsed by"
# A connector to a hosted service copies nothing here; the service's own terms apply.
VENDOR_TERMS = "LicenseRef-vendor-terms"
# What a connector's server may say, as duskcode's reader takes it (store/connector.rs).
SERVER_FIELDS = {"url", "command", "release", "args", "auth", "secrets", "docs", "run_by", "reaches"}
CONNECTOR_FIELDS = {"name", "version", "description", "server"}
RUNNERS = {"npx": "@", "uvx": "==="}
MAX_SECRETS = 4
# A local server from a pinned GitHub release (docs/connectors.md, "A release binary"):
# one archive per platform, named by its Rust target triple, with its SHA-256, the path
# of the binary inside it and, optionally, its size. Only the official list's Official
# items may carry one. These rules are duskcode's (store/connector/release.rs) or
# stricter, never looser: an entry its reader refuses fails the whole signed list.
RELEASE_FIELDS = {"repository", "tag", "assets"}
ASSET_FIELDS = {"file", "sha256", "binary"}
ASSET_OPTIONAL = {"size"}
TARGETS = ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-musl",
           "aarch64-unknown-linux-musl", "x86_64-apple-darwin", "aarch64-apple-darwin",
           "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc")
GITHUB_OWNER = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?")
GITHUB_NAME = re.compile(r"[A-Za-z0-9_-][A-Za-z0-9._-]{0,99}")
RELEASE_TAG = re.compile(r"v?[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.-]{1,40})?")
RELEASE_FILE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._+-]*")
SHA256 = re.compile(r"[0-9a-f]{64}")
BINARY_PART = re.compile(r"[A-Za-z0-9_+-][A-Za-z0-9._+-]{0,63}")
MAX_TAG = 64
MAX_RELEASE_FILE = 128
MAX_ASSETS = 8
MAX_BINARY_PATH = 200
MAX_BINARY_DEPTH = 8
# The largest archive duskcode downloads (release.rs MAX_DOWNLOAD).
MAX_RELEASE_BYTES = 128 * 1024 * 1024
MAX_ARGS = 16

WORD = re.compile(r"^[a-z0-9-]{1,32}$")
PACK_NAME = re.compile(r"^[a-z0-9-]{1,64}$")
PLUGIN_NAME = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}$")
PACK_FIELDS = {"name", "title", "description", "vendor", "kind", "items", "license"}
ITEM_FILE = {"skills": "SKILL.md", "agents": "AGENT.md"}
MAX_TEXT = 1024
MAX_ITEMS = 256
MAX_FILES = 4000
MAX_FILE_BYTES = 4 * 1024 * 1024
MAX_PACK_BYTES = 256 * 1024 * 1024
MAX_PATH = 300
# What a plugin brings, as duskcode's reader caps it (store/index.rs check_brings).
MAX_SERVERS = 16
MAX_PROGRAMS = 8
MAX_LINE = 200
# A plugin that brings a whole desktop interface (duskcode's docs/plugins.md, "Interfaces"):
# what its plugin.yml `interface` holds, and what it may ask for beyond a signed-in client.
INTERFACE_FIELDS = {"command", "title", "needs"}
NEEDS = ("terminal", "file_write", "mcp_config")
MAX_TITLE = 40
MAX_AUTHOR = 64


def author_line(meta):
    """The one `author` line of a catalog.yml entry: its `author`, or its `authors` list
    joined with ", " (the owner first for an Official item). The list stays one string in
    the index, so a duskcode that reads a single name still reads it."""
    names = meta.get("authors")
    if isinstance(names, list) and names and all(isinstance(n, str) for n in names):
        return ", ".join(names)
    return meta.get("author")


def badge(author, upstream=None):
    """Official for the owner's own work, Verified for work that came from anybody else.
    Of several authors ("Duskcode, fuad00", or a list) the first one earns the badge."""
    first = author[0] if isinstance(author, list) and author else author
    first = first.split(",")[0].strip() if isinstance(first, str) else None
    return "official" if first in OWNERS and not upstream else "verified"


def license_ok(text):
    """An SPDX expression of the licenses above joined by AND or OR."""
    parts = text.split() if isinstance(text, str) else []
    return bool(parts) and len(parts) % 2 == 1 and all(p in LICENSES for p in parts[::2]) \
        and all(p in ("AND", "OR") for p in parts[1::2])


def plain(text, limit=MAX_TEXT):
    return isinstance(text, str) and 0 < len(text) <= limit and not any(ord(c) < 0x20 or ord(c) == 0x7F for c in text)


def https(text):
    return plain(text, 200) and text.startswith("https://") and " " not in text


def company_in(text):
    words = set(re.split(r"[^a-z0-9]+", text.lower()))
    return next((c for c in COMPANIES if c in words), None)


def meta_problems(name, meta):
    """The categories and tags of one catalog.yml entry."""
    found = []
    categories = meta.get("categories")
    if not isinstance(categories, list) or not 1 <= len(categories) <= MAX_CATEGORIES \
            or len(set(categories)) != len(categories) or not all(c in CATEGORIES for c in categories):
        found.append(f"{name}: categories are 1 to {MAX_CATEGORIES} of {' '.join(CATEGORIES)}")
    tags = meta.get("tags", [])
    if not isinstance(tags, list) or len(tags) > MAX_TAGS or not all(isinstance(t, str) and WORD.match(t) for t in tags):
        found.append(f"{name}: tags are up to {MAX_TAGS} words of a-z, 0-9 and -")
    return found


def category_problems(name, meta):
    """The one primary `category` of a catalog.yml entry, from the Workshop taxonomy."""
    if meta.get("category") not in TAXONOMY_SLUGS:
        return [f"{name}: category is one of {' '.join(TAXONOMY_SLUGS)}"]
    return []


def credit_problems(name, author, license, source, connector=False):
    found = []
    if not plain(author, MAX_AUTHOR) or not line_ok(author, MAX_AUTHOR):
        found.append(f"{name}: no author, or not one plain line of up to {MAX_AUTHOR} characters")
    elif not all(part.strip() for part in author.split(",")):
        found.append(f"{name}: an author between the commas is empty")
    if not (license_ok(license) or connector and license == VENDOR_TERMS):
        found.append(f"{name}: the license is not an SPDX expression of {', '.join(LICENSES)}")
    if not https(source):
        found.append(f"{name}: the source is not an https address")
    return found


def front_matter(file):
    text = file.read_text(errors="replace")
    if not text.startswith("---\n") or "\n---" not in text[4:]:
        return None
    try:
        front = yaml.safe_load(text[4:text.index("\n---", 4)])
    except yaml.YAMLError:
        return None
    return front if isinstance(front, dict) else None


def files_problems(folder):
    """Plain text files only, within the caps the reader unpacks."""
    found, count, total = [], 0, 0
    for path in sorted(folder.rglob("*")):
        rel = path.relative_to(folder.parent.parent)
        mode = path.lstat().st_mode
        if stat.S_ISDIR(mode):
            continue
        if not stat.S_ISREG(mode):
            found.append(f"{rel}: not a plain file (links are refused)")
            continue
        count += 1
        total += path.stat().st_size
        if len(str(path.relative_to(folder))) > MAX_PATH:
            found.append(f"{rel}: the path is over {MAX_PATH} bytes")
        if path.stat().st_size > MAX_FILE_BYTES:
            found.append(f"{rel}: over {MAX_FILE_BYTES} bytes")
        elif mode & 0o111:
            found.append(f"{rel}: executable; a pack holds no programs")
        elif b"\0" in path.read_bytes()[:8192]:
            found.append(f"{rel}: a binary file; a pack is text")
    if count > MAX_FILES or total > MAX_PACK_BYTES:
        found.append(f"{folder.name}: {count} files, {total} bytes; at most {MAX_FILES} files and {MAX_PACK_BYTES} bytes")
    return found


def pack_problems(folder, meta):
    name = folder.name
    try:
        pack = yaml.safe_load((folder / "pack.yml").read_text())
    except (OSError, yaml.YAMLError) as error:
        return [f"{name}: pack.yml cannot be read: {error}"]
    if not isinstance(pack, dict) or not PACK_FIELDS <= set(pack) or set(pack) - PACK_FIELDS - {"upstream"}:
        return [f"{name}: pack.yml holds {' '.join(sorted(PACK_FIELDS))} and optionally upstream, nothing else"]
    found = []
    if pack["name"] != name or not PACK_NAME.match(name):
        found.append(f"{name}: the name is the folder's, of a-z, 0-9 and -")
    if not all(plain(pack[key]) for key in ("title", "description", "vendor")):
        found.append(f"{name}: title, description and vendor are one line of up to {MAX_TEXT} characters")
    upstream = pack.get("upstream")
    found += credit_problems(name, pack["vendor"], pack["license"], upstream or "https://own.work")
    if company := company_in(f"{name} {pack['title']}"):
        found.append(f"{name}: the name or title carries the company name {company}; name it in vendor")
    file = ITEM_FILE.get(pack["kind"])
    items = pack["items"]
    if not file or not isinstance(items, list) or not 1 <= len(items) <= MAX_ITEMS \
            or not all(isinstance(i, str) and PACK_NAME.match(i) for i in items):
        return found + [f"{name}: kind is skills or agents, with 1 to {MAX_ITEMS} items of a-z, 0-9 and -"]
    here = {p.name for p in folder.iterdir() if p.name not in ("pack.yml", ".DS_Store")}
    if here != set(items) or len(set(items)) != len(items):
        found.append(f"{name}: items are not exactly the folders beside pack.yml: {sorted(here ^ set(items))}")
    for item in sorted(here & set(items)):
        front = front_matter(folder / item / file) if (folder / item / file).is_file() else None
        if not front or front.get("name") != item or not front.get("description"):
            found.append(f"{name}/{item}: no {file} whose front matter has this name and a description")
        if upstream and not (list((folder / item).glob("LICENSE*")) and (folder / item / "NOTICE.md").is_file()):
            found.append(f"{name}/{item}: work from an upstream keeps its LICENSE* and a NOTICE.md")
    if upstream and UNAFFILIATED not in pack["description"].lower():
        found.append(f"{name}: the description of work from an upstream says \"{UNAFFILIATED} <author>\"")
    return found + files_problems(folder) + meta_problems(name, meta)


def line_ok(text, limit=MAX_LINE):
    """One plain line as duskcode reads it: not padded, no control or bidi character."""
    bidi = lambda c: 0x202A <= ord(c) <= 0x202E or 0x2066 <= ord(c) <= 0x2069
    return isinstance(text, str) and text.strip() == text and 0 < len(text) <= limit \
        and not any(ord(c) < 0x20 or 0x7F <= ord(c) <= 0x9F or bidi(c) for c in text)


def brings(folder, manifest):
    """A plugin's `mcp`, `programs` and `skills` as format 3 lists them and as duskcode
    derives them from the package's plugin.yml (store/mod.rs `servers`, manifest.rs
    `programs`, the folders under skills/): servers sorted by name, programs (its
    platform, panel, contract program, interface, hooks, command wrapper, buttons and
    setting actions) sorted and each once, skills by folder name."""
    servers = []
    for name, server in sorted((manifest.get("mcp") or {}).items()):
        if "url" in server:
            servers.append({"name": name, "url": server["url"]})
        else:
            servers.append({"name": name, "command": server.get("command"),
                            **({"args": server["args"]} if server.get("args") else {})})
    commands = [manifest["platform"]["command"]] if manifest.get("platform") else []
    commands += [manifest["ui"]["command"]] if manifest.get("ui") else []
    commands += [manifest["provides"]["command"]] if manifest.get("provides") else []
    commands += [manifest["interface"]["command"]] if manifest.get("interface") else []
    commands += [hook["command"] for hook in manifest.get("hooks") or []]
    commands += [manifest["command_wrapper"]] if manifest.get("command_wrapper") else []
    for button in manifest.get("buttons") or []:
        action = button["action"]
        if "run" in action:
            commands.append(action["run"])
        elif "window" in action:
            commands.append(action["window"])
    commands += [setting["run"] for setting in (manifest.get("settings") or [])
                 if isinstance(setting, dict) and setting.get("run") is not None]
    programs = sorted({" ".join(command) for command in commands})
    skills = sorted(p.name for p in (folder / "skills").iterdir() if p.is_dir()) \
        if (folder / "skills").is_dir() else []
    return {"mcp": servers, "programs": programs, "skills": skills}


def brings_problems(name, found):
    """The caps and shapes duskcode's reader applies to what a plugin brings."""
    servers, programs, skills = found["mcp"], found["programs"], found["skills"]
    problems = []
    if len(servers) > MAX_SERVERS:
        problems.append(f"{name}: at most {MAX_SERVERS} MCP servers")
    for server in servers:
        url, command = server.get("url"), server.get("command")
        line = url if url is not None else " ".join([command or "", *server.get("args", [])])
        if not WORD.match(server["name"]) or (url is None) == (command is None) \
                or (url is not None and not https(url)) or not line_ok(line):
            problems.append(f"{name}: the MCP server {server['name']} is a word with a command or an https url, one line of up to {MAX_LINE}")
    if len(programs) > MAX_PROGRAMS or not all(line_ok(p) for p in programs):
        problems.append(f"{name}: programs are up to {MAX_PROGRAMS} plain lines of up to {MAX_LINE}")
    if len(skills) > MAX_ITEMS or not all(PACK_NAME.match(s) for s in skills):
        problems.append(f"{name}: skills are up to {MAX_ITEMS} folders of a-z, 0-9 and -")
    return problems


def interface(manifest):
    """The `interface` object of a format 3 entry, copied from plugin.yml: its title and
    what it needs. None for a plugin that brings no interface."""
    part = manifest.get("interface")
    if not part:
        return None
    return {"title": part.get("title"), "needs": list(part.get("needs") or [])}


def interface_object_problems(name, part):
    """The list's `interface` object as duskcode's reader takes it: exactly a title of one
    line and the needs, each known and once."""
    if not isinstance(part, dict) or not {"title"} <= set(part) <= {"title", "needs"}:
        return [f"{name}: interface is exactly title and needs"]
    found = []
    if not line_ok(part["title"], MAX_TITLE):
        found.append(f"{name}: the interface's title is one plain line of 1 to {MAX_TITLE} characters")
    needs = part.get("needs", [])
    if not isinstance(needs, list) or len(set(map(str, needs))) != len(needs) or not all(n in NEEDS for n in needs):
        found.append(f"{name}: the interface's needs are any of {' '.join(NEEDS)}, each once")
    return found


def interface_problems(name, manifest):
    """plugin.yml's `interface` by the rules duskcode reads it with."""
    part = manifest.get("interface")
    if part is None:
        return []
    if not isinstance(part, dict) or not {"command", "title"} <= set(part) <= INTERFACE_FIELDS:
        return [f"{name}: plugin.yml's interface holds command, title and optionally needs"]
    found = interface_object_problems(name, interface(manifest))
    command = part["command"]
    if not isinstance(command, list) or not command or not all(isinstance(w, str) and w for w in command):
        found.append(f"{name}: the interface's command is a list of words, none empty")
    if any(manifest.get(key) for key in ("provides", "platform", "ui")):
        found.append(f"{name}: an interface plugin cannot also have provides, a platform or ui")
    if manifest.get("clients") not in (None, [], ["gui"]):
        found.append(f"{name}: only the desktop app opens an interface: clients is empty or [gui]")
    return found


def serves_provider(manifest):
    """The plugin brings a service's models (`provides.provider`), and is named for it."""
    provides = manifest.get("provides") if isinstance(manifest, dict) else None
    return isinstance(provides, dict) and "provider" in provides


def clients_ok(clients):
    """`clients` in plugin.yml: the clients the plugin is for, so each lists only its own."""
    return isinstance(clients, list) and clients and len(set(map(str, clients))) == len(clients) \
        and all(client in CLIENTS for client in clients)


def plugin_problems(folder, meta):
    name = folder.name
    try:
        manifest = yaml.safe_load((folder / "plugin.yml").read_text())
    except (OSError, yaml.YAMLError) as error:
        return [f"{name}: plugin.yml cannot be read: {error}"]
    found = []
    if not isinstance(manifest, dict) or manifest.get("name") != name or not PLUGIN_NAME.match(name) \
            or not plain(str(manifest.get("version", "")), 40):
        found.append(f"{name}: plugin.yml has the folder's name and a version")
    if isinstance(manifest, dict) and not clients_ok(manifest.get("clients")):
        found.append(f"{name}: plugin.yml names the clients it is for, each once: {' '.join(CLIENTS)}")
    if not serves_provider(manifest) and (company := company_in(name)):
        found.append(f"{name}: the name carries the company name {company}")
    if isinstance(manifest, dict):
        try:
            found += interface_problems(name, manifest)
            found += brings_problems(name, brings(folder, manifest))
        except (KeyError, TypeError, AttributeError) as error:
            found.append(f"{name}: plugin.yml's mcp, platform, ui, interface, hooks, buttons or settings cannot be read: {error}")
    if "authors" in meta:
        names = meta["authors"]
        if "author" in meta or not isinstance(names, list) or not names \
                or not all(isinstance(n, str) and n.strip() == n and n and "," not in n for n in names):
            found.append(f"{name}: authors is a list of names without commas, in place of author")
    return found + credit_problems(name, author_line(meta), meta.get("license"), meta.get("source")) \
        + meta_problems(name, meta)


def public_https(url):
    """An https address on a named public host, as duskcode's reader wants a connector's."""
    if not https(url):
        return False
    host = url[len("https://"):].split("/", 1)[0].split("?", 1)[0]
    if "@" in host or "#" in url:
        return False
    host = host.rsplit(":", 1)[0] if host.count(":") == 1 else host
    if re.fullmatch(r"[0-9.]+|\[.*\]", host):
        return False
    return "." in host.rstrip(".") and not host.lower().rstrip(".").endswith(
        (".localhost", ".local", ".internal", ".test", ".home.arpa"))


def server_problems(name, server):
    """A connector's `server`: an https address on a public host, npx/uvx with a package
    pinned to one exact version, or a GitHub release pinned to one tag with the SHA-256 of
    each platform's archive; how it signs in; the names of its secrets, never values."""
    if not isinstance(server, dict) or set(server) - SERVER_FIELDS:
        return [f"{name}: server holds {' '.join(sorted(SERVER_FIELDS))}, nothing else"]
    found = []
    url, command, args = server.get("url"), server.get("command"), server.get("args") or []
    auth, secrets = server.get("auth", "none"), server.get("secrets") or []
    release = server.get("release")
    if [url, command, release].count(None) != 2:
        found.append(f"{name}: a server has one of a url, a command or a release")
    elif url is not None:
        if not public_https(url):
            found.append(f"{name}: the url is not https on a named public host")
        if args:
            found.append(f"{name}: a remote server has no args")
    elif release is not None:
        found += release_problems(name, release)
        if not isinstance(args, list) or len(args) > MAX_ARGS or not all(isinstance(a, str) and line_ok(a) for a in args):
            found.append(f"{name}: args are up to {MAX_ARGS} plain lines")
    else:
        found += command_problems(name, command, args)
        line = " ".join([command, *args])
        if not line_ok(line):
            found.append(f"{name}: the command is not one plain line of up to {MAX_LINE}")
    if auth not in ("none", "oauth", "key"):
        found.append(f"{name}: auth is none, oauth or key")
    elif auth == "key" and not 1 <= len(secrets) <= MAX_SECRETS:
        found.append(f"{name}: a key names 1 to {MAX_SECRETS} secrets the user fills in")
    elif auth != "key" and secrets:
        found.append(f"{name}: secrets only with auth: key")
    if auth == "oauth" and url is None:
        found.append(f"{name}: only a remote server signs in")
    pattern = r"[A-Za-z0-9-]{1,64}" if url is not None else r"[A-Za-z_][A-Za-z0-9_]{0,63}"
    if not all(isinstance(s, str) and re.fullmatch(pattern, s) for s in secrets) \
            or len({str(s).lower() for s in secrets}) != len(secrets):
        found.append(f"{name}: secrets are header names (remote) or variable names (local), once each")
    if "docs" in server and not https(server["docs"]):
        found.append(f"{name}: docs is an https address")
    if server.get("run_by", "vendor") not in ("vendor", "community"):
        found.append(f"{name}: run_by is vendor or community")
    if not line_ok(server.get("reaches")):
        found.append(f"{name}: reaches is one plain line of up to {MAX_LINE}: what the agent reaches")
    return found


def archive_of(target):
    """The archive duskcode takes for a platform: .zip on Windows, .tar.gz elsewhere."""
    return ".zip" if "-windows-" in target else ".tar.gz"


def binary_path_ok(path, windows):
    """A relative path inside the archive, `/` between its parts: no absolute path, no part
    that starts with a dot (so never `.` or `..`), plain names only; `.exe` exactly on
    Windows."""
    if not isinstance(path, str) or not 0 < len(path) <= MAX_BINARY_PATH:
        return False
    parts = path.split("/")
    return len(parts) <= MAX_BINARY_DEPTH \
        and all(BINARY_PART.fullmatch(p) for p in parts) \
        and parts[-1].lower().endswith(".exe") == windows


def repository_ok(repository):
    """owner/name as GitHub allows them: an owner of 1 to 39 letters, digits and inner
    hyphens; a name of up to 100 plain characters that does not start with a dot."""
    if not isinstance(repository, str) or repository.count("/") != 1:
        return False
    owner, name = repository.split("/")
    return bool(GITHUB_OWNER.fullmatch(owner) and GITHUB_NAME.fullmatch(name))


def release_problems(name, release):
    """A pinned GitHub release: owner/name on github.com, one exact tag (never latest),
    and for each platform the archive's file name, its SHA-256, the binary inside it and,
    when given, its size."""
    if not isinstance(release, dict) or set(release) != RELEASE_FIELDS:
        return [f"{name}: a release holds {' '.join(sorted(RELEASE_FIELDS))}, nothing else"]
    found = []
    repository, tag, assets = release["repository"], release["tag"], release["assets"]
    if not repository_ok(repository):
        found.append(f"{name}: the release's repository is owner/name on github.com")
    if not isinstance(tag, str) or len(tag) > MAX_TAG or not RELEASE_TAG.fullmatch(tag):
        found.append(f"{name}: the release's tag is one exact version of up to {MAX_TAG} characters, "
                     "v1.2.3, never latest")
    if not isinstance(assets, dict) or not 0 < len(assets) <= MAX_ASSETS:
        return found + [f"{name}: a release names an archive for 1 to {MAX_ASSETS} platforms"]
    files = set()
    for target, asset in assets.items():
        if target not in TARGETS:
            found.append(f"{name}: {target} is not one of the platforms {' '.join(TARGETS)}")
            continue
        if not isinstance(asset, dict) or not ASSET_FIELDS <= set(asset) <= ASSET_FIELDS | ASSET_OPTIONAL:
            found.append(f"{name}: {target} holds {' '.join(sorted(ASSET_FIELDS))} and maybe size, nothing else")
            continue
        file, archive = asset["file"], archive_of(target)
        if not isinstance(file, str) or len(file) > MAX_RELEASE_FILE or not RELEASE_FILE.fullmatch(file) \
                or not file.endswith(archive) or len(file) == len(archive):
            found.append(f"{name}: {target}: the file is a plain {archive} name of the release, "
                         f"up to {MAX_RELEASE_FILE} characters")
        elif file in files:
            found.append(f"{name}: {target}: {file} is named for two platforms")
        else:
            files.add(file)
        if not isinstance(asset["sha256"], str) or not SHA256.fullmatch(asset["sha256"]):
            found.append(f"{name}: {target}: the sha256 is 64 lowercase hex digits")
        size = asset.get("size")
        if "size" in asset and (type(size) is not int or not 0 < size <= MAX_RELEASE_BYTES):
            found.append(f"{name}: {target}: the size is the archive's bytes, 1 to {MAX_RELEASE_BYTES}")
        if not binary_path_ok(asset["binary"], "-windows-" in target):
            found.append(f"{name}: {target}: the binary is a plain relative path inside the archive, "
                         "with / between its parts, none starting with a dot, ending in .exe on Windows only")
    return found


def command_problems(name, command, args):
    """npx -y or uvx, then the package pinned to one version, then its own arguments."""
    if command not in RUNNERS:
        return [f"{name}: the command is npx or uvx"]
    if not isinstance(args, list) or len(args) > MAX_ARGS or not all(isinstance(a, str) and line_ok(a) for a in args):
        return [f"{name}: args are up to {MAX_ARGS} plain lines"]
    start = next((i for i, arg in enumerate(args) if not arg.startswith("-")), None)
    if start is None:
        return [f"{name}: no package"]
    flags = {"-y", "--yes"} if command == "npx" else set()
    if not set(args[:start]) <= flags or command == "npx" and start == 0:
        return [f"{name}: npx takes -y before the package and nothing else"]
    package, sep = args[start], RUNNERS[command]
    package_name, _, version = package.rpartition(sep) if sep == "@" else package.partition(sep)
    if not package_name or not re.fullmatch(r"[A-Za-z0-9@/._-]+", package_name) \
            or not re.fullmatch(r"[0-9][A-Za-z0-9.+-]*", version):
        return [f"{name}: the package is pinned to one exact version: name{sep}1.2.3"]
    return []


def connector_problems(folder, meta):
    name = folder.name
    try:
        doc = yaml.safe_load((folder / "connector.yml").read_text())
    except (OSError, yaml.YAMLError) as error:
        return [f"{name}: connector.yml cannot be read: {error}"]
    if not isinstance(doc, dict) or set(doc) != CONNECTOR_FIELDS:
        return [f"{name}: connector.yml holds {' '.join(sorted(CONNECTOR_FIELDS))}, nothing else"]
    found = []
    if doc["name"] != name or not WORD.match(name):
        found.append(f"{name}: the name is the folder's, a word of a-z, 0-9 and - (its MCP server's name)")
    if not plain(str(doc["version"]), 40):
        found.append(f"{name}: no version")
    if not plain(doc["description"]):
        found.append(f"{name}: the description is one line of up to {MAX_TEXT} characters")
    elif badge(meta.get("author")) == "verified" and UNAFFILIATED not in doc["description"].lower():
        found.append(f"{name}: the description of somebody else's server says \"{UNAFFILIATED} <author>\"")
    if {p.name for p in folder.iterdir()} - {"connector.yml", ".DS_Store"}:
        found.append(f"{name}: a connector's folder holds only connector.yml")
    if isinstance(doc["server"], dict) and "release" in doc["server"] and badge(meta.get("author")) != "official":
        found.append(f"{name}: a program from a release runs with the user's rights; only the owner's own connector names one")
    return found + server_problems(name, doc["server"]) + credit_problems(
        name, meta.get("author"), meta.get("license"), meta.get("source"), connector=True) \
        + meta_problems(name, meta)


def picture_problems(root, name, meta):
    found = []
    for file in root.glob(f"covers/{name}.*"):
        if why := pictures.problem(f"covers/{file.name}", file.read_bytes(), pictures.COVER_LIMIT):
            found.append(f"covers/{file.name}: {why}")
    shots = meta.get("screenshots") or []
    if not isinstance(shots, list) or len(shots) > pictures.MAX_SCREENSHOTS:
        return found + [f"{name}: at most {pictures.MAX_SCREENSHOTS} screenshots"]
    for shot in shots:
        if not isinstance(shot, dict) or set(shot) - {"file", "caption"} or "/" in shot.get("file", "/"):
            found.append(f"{name}: a screenshot is {{file, caption}} with a plain file name")
            continue
        path = f"screenshots/{name}/{shot['file']}"
        file = root / path
        if not file.is_file() or file.is_symlink():
            found.append(f"{path} is not a file")
        elif why := pictures.problem(path, file.read_bytes(), pictures.SCREENSHOT_LIMIT):
            found.append(f"{path}: {why}")
        if "caption" in shot and not pictures.caption_ok(shot["caption"]):
            found.append(f"{path}: the caption is not one plain line of up to {pictures.MAX_CAPTION} characters")
    return found


def problems(root):
    """Everything wrong with the repository at `root`, and its items as (kind, name, badge)."""
    root = pathlib.Path(root)
    try:
        catalog = yaml.safe_load((root / "catalog.yml").read_text())
    except (OSError, yaml.YAMLError) as error:
        return [f"catalog.yml cannot be read: {error}"], []
    if not isinstance(catalog, dict) or set(catalog) - {"plugins", "packs", "connectors"}:
        return ["catalog.yml holds plugins, packs and connectors, nothing else"], []
    found, items = [], []
    kinds = (("packs", "pack.yml", pack_problems, {"category", "categories", "tags", "screenshots"}),
             ("plugins", "plugin.yml", plugin_problems,
              {"category", "categories", "tags", "screenshots", "author", "authors", "license", "source"}),
             ("connectors", "connector.yml", connector_problems,
              {"category", "categories", "tags", "screenshots", "author", "license", "source"}))
    for kind, manifest, check, fields in kinds:
        listed = catalog.get(kind) or {}
        folders = {f.parent.name: f.parent for f in root.glob(f"{kind}/*/{manifest}")}
        if kind == "packs":
            # Packs pinned in their author's repository (pinned.py) are packs of the list too.
            for f in root.glob(f"pinned/*/{manifest}"):
                if f.parent.name in folders:
                    found.append(f"{f.parent.name}: in packs/ and in pinned/")
                folders[f.parent.name] = f.parent
        for name in sorted(set(listed) ^ set(folders)):
            found.append(f"{name}: in catalog.yml or in {kind}/, not in both")
        for name in sorted(set(listed) & set(folders)):
            meta = listed[name]
            if not isinstance(meta, dict) or set(meta) - fields:
                found.append(f"{name}: catalog.yml takes {' '.join(sorted(fields))} for one of the {kind}")
                continue
            is_pinned = folders[name].parent.name == "pinned"
            if is_pinned:
                import pinned
            found += (pinned.problems if is_pinned else check)(folders[name], meta) + picture_problems(root, name, meta) \
                + category_problems(name, meta)
            if kind == "packs":
                pack = yaml.safe_load((folders[name] / manifest).read_text())
                mark = badge(pack.get("vendor"), pack.get("upstream") or pack.get("repo")) if isinstance(pack, dict) else "?"
            else:
                mark = badge(author_line(meta))
            items.append((kind[:-1], name, mark))
    if len({name for _, name, _ in items}) != len(items):
        found.append("two items share a name")
    return found, items
