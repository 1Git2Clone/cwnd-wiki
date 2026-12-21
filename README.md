# cwnd-wiki

[![Wiki](https://img.shields.io/badge/wiki-cwnd.miraheze.org-f5c542)](https://cwnd.miraheze.org)
[![CI](https://github.com/1Git2Clone/cwnd-wiki/actions/workflows/ci.yml/badge.svg)](https://github.com/1Git2Clone/cwnd-wiki/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/1Git2Clone/cwnd-wiki)](LICENSE)

Tooling for the game's MediaWiki (Miraheze).

Community-run wiki tooling for *Craftwars: NewDawn*, made with help from the game's developer. Not affiliated with or endorsed by Roblox Corporation.

The MIT license covers the code in this repo. Game content (item names, stats, lore, images) belongs to the game's developer; wiki text is CC BY-SA 4.0.

## How the wiki is laid out

- **`Module:Items/data.json`**: every item's data, written only by the import bot. Nobody edits it by hand.
- **`Module:Item`** (`pages/Module:Item.lua`): reads that data and renders it.
- **`{{Item}}`, `{{Item stats}}`, `{{Item abilities}}`** (`pages/Template:*.wiki`): the infobox, stats table and abilities table. Each one defaults to the current page's item.
- **Item page layout**: item pages have the infobox, an intro, then `== Stats ==` (starting with `{{Item stats}}`), `== Abilities ==` (starting with `{{Item abilities}}`) and `== Notes ==`. New pages start from `Template:Item preload`; nothing enforces the layout.
- **Item pages**: written entirely by people, using those templates. The bot never touches them. `pages/seed/` holds an example page.

## Tool

```sh
cargo run -- pages [dir] [--dry-run] [--force]       # push pages/*.wiki and *.lua: "Module:Item.lua" -> Module:Item
cargo run -- data items.json [--dry-run] [--force]   # validate items and write Module:Items/data.json
cargo run -- upload images/ [--dry-run] [--text "[[Category:Images]]"]   # upload images, skipping existing files
cargo run -- schema                                  # JSON Schema of items.json (also in data/items.schema.json)
```

Order on a new wiki: `pages`, then `data`, then write item pages by hand. `pages` and `data` never overwrite a page a person edited last unless you pass `--force`; edits by any account in the `bot` group (say, a second importer) count as the tool's own. Identical content counts as unchanged.

The tool logs in with a bot password set in `WIKI_API`, `WIKI_USER` (`Name@appid`) and `WIKI_PASS`, read from the environment or a git-ignored dotenv file in the repo. For a second wiki, keep its login in another file and pass it with `--env-file`, e.g. `cwnd-wiki pages --env-file .env.miraheze`. The input format is `data/items.schema.json` (generated from `src/item.rs`; a test fails if it is stale), with an example in `data/sample-items.json`.

## Local dev wiki

```sh
just dev     # start the wiki, import everything, re-import whenever src/, pages/ or data/ changes
```

- **What runs:** MediaWiki 1.47.1, the same version as Miraheze, at http://localhost:8080. The first run installs it and creates an import bot.
- **Container engine:** podman, falling back to docker. Force one with `just engine=docker dev`.
- **Requirements:** [just](https://github.com/casey/just), cargo, curl and [watchexec](https://github.com/watchexec/watchexec).
- **Other recipes:** `just sync` (import once), `just down` (stop), `just reset` (delete the wiki and its data), `just test`. `just --list` shows them all.
- **Passwords from Bitwarden:** `just bw miraheze pages` runs `cwnd-wiki pages` with the login from Bitwarden instead of a file; see [Bitwarden](#bitwarden).
- **Pre-commit checks:** `git config core.hooksPath .githooks` once per clone runs the same fmt, clippy and test checks as CI before every commit.
- **Variables:** `PORT=`, `DATA=`.
- **Data:** stored in the `cwnd-wiki-data` / `cwnd-wiki-images` volumes.
- **Differences from Miraheze:** SQLite instead of MySQL, and only the extensions bundled with MediaWiki. Miraheze-only extensions are missing.

## Bitwarden

Keeps wiki logins in your Bitwarden vault instead of dotenv files. `cwnd-wiki --bw miraheze pages` (or `just bw miraheze pages`) takes the whole login from the vault item `cwnd-wiki miraheze`: its **username** is `WIKI_USER` (`Name@appid`), its **password** is the bot password, and its first **URI** is `WIKI_API` (the wiki's `api.php` URL). No dotenv file is needed, and `--dry-run` never touches the vault.

1. **Install the CLI:** `just bw-install` puts Bitwarden's official open-source build in `~/.local/bin`, checked against the SHA-256 GitHub recorded for the release. `just bw-update` upgrades it, `just bw-uninstall` removes it.
2. **Log in once per machine:** `bw login` (asks for 2FA; after that, unlocking needs only the master password).
3. **Add the login to the vault:** in the web vault, **Add → Login** named exactly `cwnd-wiki miraheze`, with username `CraftwarsNewDawnBot@importer`, the bot password, and `https://cwnd.miraheze.org/w/api.php` as the website URI. Run `bw sync` afterwards so the CLI sees it.
4. **Test with a read:** `just bw miraheze get "Template:Item stats"`. Then the wiki's dotenv file can go.

Without `BW_SESSION` set, `--bw` unlocks the vault on each run (one master-password prompt, nothing stored). To unlock once per terminal instead, `export BW_SESSION="$(bw unlock --raw)"`, and `bw lock` when done: the key stays valid until you lock, log out or unlock again. Never put it in a shell rc file.
