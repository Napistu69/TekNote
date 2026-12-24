# Changelog

All notable changes to TekNote are listed here.
Version numbers follow [Semantic Versioning](https://semver.org/).

## [0.1.2] - 2026-12-24
- Settings → Look: picking a built-in theme preset now clears saved custom colour overrides so the chosen theme takes effect immediately.
- CI: dropped the cancelled macOS job and upgraded GitHub Actions workflow steps off deprecated Node.js 20 majors.

## [0.1.1] - 2026-12-15
- No MPL-2.0 code ships: option-ext is replaced by an MIT version in patches/option-ext (as in TekWave 0.2); scripts/test_no_mpl_shipped.py checks it.
- Jungle theme accent changed to #55FF00 (was #005500); other Jungle colours unchanged.

## [0.1.0] - 2026-12-11

First version.

### Added
- **Quick stickies.** Press Ctrl+Alt+Shift+N anywhere in Windows to drop a coloured sticky note on your desktop. Seven colours, pin on top, collapse to a title bar, move and resize. Stickies reopen where you left them.
- **Notebooks.** Notebooks hold Sections, Sections hold Pages, Pages can have Subpages. Plus an Inbox, Pinned, Tags and Trash.
- **Rich editor** with headings, bold/italic, checklists, tables, images, code, quotes and [[wiki links]] between pages. A source view shows the raw Markdown. A page the rich editor can't show exactly opens in source view, so nothing is ever lost.
- **Plain files.** Every note is a Markdown file in a folder you choose (your "vault"). Sync it with anything: Syncthing, Proton Drive, Git, a USB stick.
- **Search** as you type, with filters like `tag:ark`, `notebook:TekTribe`, `is:sticky`, `-draft`. Save searches you use often.
- **Safe with sync tools.** If two devices change the same note, TekNote keeps both copies and shows you the conflict instead of overwriting.
- **Trash** keeps deleted notes for 30 days.
- **Importers** for Markdown/Obsidian folders and the classic Windows Sticky Notes database (plum.sqlite). Your original files are only read, never changed.
- **Settings:** five themes (Ember, Jungle, Obsidian Night, Sacred Grove, Golden Dawn), your own text/accent/background/button colours, font, text size up to 200%, hotkey.
- **About** screen with GitHub and overseer.ae links.
- **Self-check:** `TekNote.exe --diagnose` tests the vault, search, importers and stickies in a temp folder and proves no network code is built in.
- **Ember glass title bar** with minimize, maximize/restore and close (close keeps TekNote in the tray). It replaces the Windows title bar, which took the system accent colour.
- Sharp on 4K and high-DPI screens; layout adapts to narrow windows and large text.
- No account, no cloud of ours, no telemetry. The only network call is the optional update check, off by default.
