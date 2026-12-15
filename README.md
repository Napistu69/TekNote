# TekNote

**Sticky notes and notebooks in plain files. Offline, free, yours.**

TekNote is a notes app for Windows (also builds for macOS and Linux). It mixes two things:

- **Quick stickies**: press a key anywhere and a small coloured note pops onto your desktop.
- **Notebooks**: a tidy library of Notebooks → Sections → Pages, with tags and fast search.

Every note is saved as a normal Markdown text file in a folder you pick. No account, no cloud of ours, no telemetry. If TekNote ever disappeared tomorrow, your notes would still open in Notepad.

![TekNote main window](docs/shots/main.png)

| Sticky | Settings | About |
|---|---|---|
| ![Sticky](docs/shots/sticky.png) | ![Settings](docs/shots/settings.png) | ![About](docs/shots/about.png) |

## Install (Windows)

1. Go to the [Releases page](https://github.com/Napistu69/TekNote/releases).
2. Download **TekNote_0.1.1_x64-setup.exe** (installer) or **TekNote-0.1.1-windows-portable.zip** (no install, unzip and run).
3. Windows may show "Windows protected your PC" because the app isn't signed with a paid certificate. Click **More info → Run anyway**.

TekNote needs Microsoft Edge WebView2, which is already part of Windows 10 and 11.

## First start

TekNote asks where to keep your notes. Pick **Create a new vault** (for example `Documents\TekNote Vault`) or open a folder you already have, such as an Obsidian vault.

## Everyday use

| To… | Do this |
|---|---|
| Drop a sticky anywhere | **Ctrl+Alt+Shift+N** (change it in Settings) |
| New page | **Ctrl+N** or the **New page** button |
| Search | **Ctrl+K**, then type. Add filters: `tag:ark`, `notebook:TekTribe`, `is:sticky`, `is:pinned`, `-draft` (leave out) |
| Keep a search | Search, then **Save search**. It appears in the sidebar. |
| Link pages | Type `[[Page name]]` |
| Turn a sticky into a page | On the sticky, click the ↑ arrow and choose a notebook and section |
| See the raw text | Click `</>` at the right end of the toolbar |
| Get a note back | Open **Trash**. Notes stay there for 30 days. |

TekNote keeps running in the system tray when you close the window, so the sticky hotkey always works. Right-click the tray icon to quit.

## Bring your old notes

Open **Import** (the download-arrow button):

- **Markdown / Obsidian folder**: copies (or links) a folder of `.md` files, keeping wiki links and pictures.
- **Windows Sticky Notes**: reads the classic Sticky Notes database (`plum.sqlite`). TekNote finds it for you.

Your original files are only read. TekNote never changes them.

## Syncing between computers

TekNote doesn't sync by itself, on purpose. Put the vault folder in any sync tool you trust: Syncthing, Proton Drive, Git, a NAS or a USB stick. If two computers change the same note at once, TekNote keeps both versions and shows you the conflict so you can choose.

## Settings

Five themes (Ember, Jungle, Obsidian Night, Sacred Grove, Golden Dawn), your own text/accent/background/button colours, font, text size (up to 200%), the sticky hotkey, and whether stickies reopen at start. The update check is **off** by default. When you turn it on, it only asks GitHub for the latest version number when you press **Check now**.

## Check that everything works

Open a terminal in the TekNote folder and run:

```
TekNote.exe --diagnose
```

It tests the vault, search, importers and stickies in a temporary folder and confirms there's no network code built in. The result is also saved to `%TEMP%\teknote-diagnose.txt`.

## Where things live

- **Your notes**: the vault folder you picked. `Inbox/` for quick notes and stickies, `Notebooks/<Notebook>/<Section>/<Page>.md` for the library, `.trash/` for deleted notes.
- **This computer only** (safe to delete, it rebuilds): the search index and sticky window positions, in `%LOCALAPPDATA%\TekNote`.

## Build it yourself

You need Node.js 20+, Rust (stable) and, on Linux, the WebKitGTK 4.1 development packages.

```
npm ci
npm test                   # editor and search tests
cargo test -p teknote-core # storage, search, sync and importer tests
npx tauri build            # makes the installer
```

`npm run dev` opens the interface in a browser with demo notes. `npm run shots` checks the layout and retakes the screenshots. `npm run license-audit` checks every dependency's license.

## License

MIT, © 2026 Napištu / TekTribe. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

Made for the Tribe: [overseer.ae](https://overseer.ae) · [GitHub](https://github.com/Napistu69/TekNote)
