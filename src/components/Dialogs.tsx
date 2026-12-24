import { useEffect, useState } from "react";
import type { Api } from "../lib/api";
import { DEFAULT_SETTINGS, FONT_FAMILIES, formatHotkey, MAX_FONT, MIN_FONT, normalizeSettings, resolveTheme, THEMES } from "../lib/theme";
import type { AppInfo, ImportReport, MdImportOptions, Settings } from "../lib/types";
import { Brand, Icon, Modal } from "./common";

export const GITHUB_URL = "https://github.com/Napistu69/TekNote";
export const SITE_URL = "https://overseer.ae";


/** The colour the picker should start on: the custom one, else what the theme is showing now. */
function currentColour(s: Settings, k: keyof Settings["custom"]): string {
  const v = resolveTheme(s);
  const c = { text: v.text, accent: v.accent, background: v.bg2, button: v.button }[k];
  return /^#[0-9a-f]{6}$/i.test(c) ? c : "#d9a441";
}

export function SettingsDialog({ api, info, settings, onChange, onClose, onSwitchVault }: {
  api: Api; info: AppInfo | null; settings: Settings; onChange: (s: Settings) => void; onClose: () => void; onSwitchVault: () => void;
}) {
  const [hotkeyMsg, setHotkeyMsg] = useState<string | null>(info?.hotkeyError ?? null);
  const [capturing, setCapturing] = useState(false);
  const [update, setUpdate] = useState<string | null>(null);
  const [rebuild, setRebuild] = useState<string | null>(null);
  const set = async (patch: Partial<Settings>) => {
    const next = normalizeSettings({ ...settings, ...patch, custom: { ...settings.custom, ...(patch.custom ?? {}) } });
    onChange(next);
    const err = await api.setSettings(next);
    if ("hotkey" in patch) setHotkeyMsg(err);
  };
  const colour = (k: keyof Settings["custom"], label: string) => (
    <div className="colour-field">
      <label>
        <span>{label}</span>
        <input type="color" value={settings.custom[k] ?? currentColour(settings, k)} onChange={(e) => void set({ custom: { ...settings.custom, [k]: e.target.value } })} aria-label={label + " colour"} />
      </label>
      {settings.custom[k] && <button className="btn ghost small" onClick={() => void set({ custom: { ...settings.custom, [k]: null } })}>Reset</button>}
    </div>
  );
  const checkUpdate = async () => {
    setUpdate("Checking…");
    try {
      const r = await fetch("https://api.github.com/repos/Napistu69/TekNote/releases/latest", { headers: { Accept: "application/vnd.github+json" } });
      if (!r.ok) throw new Error("GitHub answered " + r.status);
      const j = await r.json();
      const latest = String(j.tag_name ?? "").replace(/^v/, "");
      setUpdate(latest && latest !== info?.version ? "Version " + latest + " is available on GitHub." : "You have the latest version.");
    } catch (e) {
      setUpdate("Could not check: " + String(e));
    }
  };
  return (
    <Modal title="Settings" onClose={onClose} wide>
      <div className="settings-grid">
        <section>
          <h3>Vault</h3>
          <p className="path" title={info?.vaultPath ?? ""}>{info?.vaultPath ?? "No vault open"}</p>
          <p className="hint">Your notes are plain Markdown files in this folder. Sync it with any tool you like (Syncthing, Proton Drive, Git, a USB stick).</p>
          <div className="row-btns">
            <button className="btn ghost small" onClick={onSwitchVault}><Icon name="folder" /> Open or create another vault</button>
            <button className="btn ghost small" onClick={async () => { setRebuild("Rebuilding…"); const s = await api.rebuildIndex(); setRebuild("Search index rebuilt: " + s.total + " pages."); }}><Icon name="refresh" /> Rebuild search index</button>
          </div>
          {rebuild && <p className="hint">{rebuild}</p>}
        </section>
        <section>
          <h3>Look</h3>
          <label className="field"><span>Theme</span>
            <select value={settings.theme} onChange={(e) => void set({ theme: e.target.value, custom: DEFAULT_SETTINGS.custom })}>
              {Object.entries(THEMES).map(([k, t]) => <option key={k} value={k}>{t.label}</option>)}
            </select>
          </label>
          <label className="field"><span>Font</span>
            <select value={settings.fontFamily} onChange={(e) => void set({ fontFamily: e.target.value })}>
              {FONT_FAMILIES.map((f) => <option key={f} value={f}>{f}</option>)}
            </select>
          </label>
          <label className="field"><span>Text size: {settings.fontSize}px</span>
            <input type="range" min={MIN_FONT} max={MAX_FONT} value={settings.fontSize} onChange={(e) => void set({ fontSize: Number(e.target.value) })} />
          </label>
          <h4>Custom colours</h4>
          <div className="colour-grid">
            {colour("text", "Text")}
            {colour("accent", "Accent")}
            {colour("background", "Background")}
            {colour("button", "Buttons")}
          </div>
          <button className="btn ghost small" onClick={() => void set({ theme: DEFAULT_SETTINGS.theme, custom: DEFAULT_SETTINGS.custom, fontFamily: DEFAULT_SETTINGS.fontFamily, fontSize: DEFAULT_SETTINGS.fontSize })}>Reset look to Ember</button>
        </section>
        <section>
          <h3>Quick sticky hotkey</h3>
          <button className={"btn ghost hotkey" + (capturing ? " on" : "")} onClick={() => setCapturing(true)} onKeyDown={(e) => {
            if (!capturing) return;
            e.preventDefault();
            if (e.key === "Escape") { setCapturing(false); return; }
            const hk = formatHotkey(e);
            if (hk) { setCapturing(false); void set({ hotkey: hk }); }
          }}>{capturing ? "Press the new keys…" : settings.hotkey}</button>
          <p className="hint">Press it anywhere in Windows to drop a new sticky. Win+Alt+S belongs to Microsoft Sticky Notes, so we don't use it.</p>
          {hotkeyMsg && <p className="hint warn-text">{hotkeyMsg}</p>}
          <label className="check"><input type="checkbox" checked={settings.reopenStickies} onChange={(e) => void set({ reopenStickies: e.target.checked })} /> Reopen my stickies when TekNote starts</label>
        </section>
        <section>
          <h3>Updates</h3>
          <label className="check"><input type="checkbox" checked={settings.updateCheck} onChange={(e) => void set({ updateCheck: e.target.checked })} /> Allow checking GitHub for a newer version</label>
          <p className="hint">Off by default. TekNote never goes online unless you turn this on and press the button. No telemetry, ever.</p>
          <button className="btn small" disabled={!settings.updateCheck} onClick={() => void checkUpdate()}>Check now</button>
          {update && <p className="hint">{update}</p>}
        </section>
      </div>
    </Modal>
  );
}

export function AboutDialog({ api, info, onClose }: { api: Api; info: AppInfo | null; onClose: () => void }) {
  return (
    <Modal title="About" onClose={onClose}>
      <div className="about">
        <img src="/icon.png" alt="" className="about-icon" />
        <Brand size="lg" />
        <p className="version">Version {info?.version ?? "0.1.2"}</p>
        <p>Offline sticky notes and notebooks in plain Markdown files. No account, no cloud of ours, no telemetry. Your notes stay yours.</p>
        <p className="muted small">Open source under the MIT License. © 2026 Napištu / TekTribe.</p>
        <div className="row-btns center">
          <button className="btn" onClick={() => void api.openUrl(GITHUB_URL)}><Icon name="github" /> GitHub</button>
          <button className="btn ghost" onClick={() => void api.openUrl(SITE_URL)}><Icon name="globe" /> overseer.ae</button>
        </div>
        <p className="muted small">This is the Tek, for the Tribe.</p>
      </div>
    </Modal>
  );
}

export function ImportDialog({ api, onClose, onDone }: { api: Api; onClose: () => void; onDone: () => void }) {
  const [tab, setTab] = useState<"md" | "plum">("md");
  const [mdPath, setMdPath] = useState("");
  const [opts, setOpts] = useState<MdImportOptions>({ mode: "copy", layout: "firstLevelNotebooks", assignIds: false });
  const [plumPath, setPlumPath] = useState("");
  const [incDeleted, setIncDeleted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { void api.defaultPlumPath().then((p) => p && setPlumPath(p)); }, [api]);
  const run = async () => {
    setBusy(true); setError(null); setReport(null);
    try {
      setReport(tab === "md" ? await api.importMarkdown(mdPath, opts) : await api.importPlum(plumPath, incDeleted));
      onDone();
    } catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  return (
    <Modal title="Import notes" onClose={onClose} wide>
      <div className="tabs" role="tablist">
        <button role="tab" aria-selected={tab === "md"} className={"tab" + (tab === "md" ? " on" : "")} onClick={() => setTab("md")}>Markdown / Obsidian folder</button>
        <button role="tab" aria-selected={tab === "plum"} className={"tab" + (tab === "plum" ? " on" : "")} onClick={() => setTab("plum")}>Windows Sticky Notes</button>
      </div>
      <p className="hint">Importers only read your old notes. They never change or delete the originals.</p>
      {tab === "md" ? (
        <div className="form">
          <div className="pick"><input value={mdPath} onChange={(e) => setMdPath(e.target.value)} placeholder="Folder with .md files" aria-label="Folder" />
            <button className="btn ghost small" onClick={async () => { const p = await api.pickFolder("Choose a Markdown or Obsidian folder"); if (p) setMdPath(p); }}>Browse…</button></div>
          <label className="check"><input type="radio" name="mode" checked={opts.mode === "copy"} onChange={() => setOpts({ ...opts, mode: "copy" })} /> Copy the notes into my vault</label>
          <label className="check"><input type="radio" name="mode" checked={opts.mode === "link"} onChange={() => setOpts({ ...opts, mode: "link" })} /> Leave them where they are and just search them (read-only)</label>
          {opts.mode === "copy" && (
            <>
              <label className="field"><span>Folder layout</span>
                <select value={opts.layout} onChange={(e) => setOpts({ ...opts, layout: e.target.value as MdImportOptions["layout"] })}>
                  <option value="firstLevelNotebooks">Top folders become notebooks, loose notes go to Inbox</option>
                  <option value="sourceAsNotebook">The whole folder becomes one notebook</option>
                </select>
              </label>
              <label className="check"><input type="checkbox" checked={opts.assignIds} onChange={(e) => setOpts({ ...opts, assignIds: e.target.checked })} /> Give every copied note a permanent ID now</label>
            </>
          )}
        </div>
      ) : (
        <div className="form">
          <div className="pick"><input value={plumPath} onChange={(e) => setPlumPath(e.target.value)} placeholder="…\Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe\LocalState" aria-label="Sticky Notes folder" />
            <button className="btn ghost small" onClick={async () => { const p = await api.pickFolder("Choose the Sticky Notes LocalState folder"); if (p) setPlumPath(p); }}>Browse…</button></div>
          <p className="hint">Close Microsoft Sticky Notes first. We copy its database to a temp folder, read the copy, then delete the copy. Text and colours come across; formatting and images come in v0.2.</p>
          <label className="check"><input type="checkbox" checked={incDeleted} onChange={(e) => setIncDeleted(e.target.checked)} /> Also bring back notes you deleted there</label>
        </div>
      )}
      <div className="row-btns">
        <button className="btn" disabled={busy || !(tab === "md" ? mdPath : plumPath)} onClick={() => void run()}><Icon name="import" /> {busy ? "Importing…" : "Import"}</button>
      </div>
      {error && <p className="notice warn">{error}</p>}
      {report && (
        <div className="notice">
          Imported {report.pagesImported} notes{report.filesCopied ? ", " + report.filesCopied + " other files" : ""}{report.skipped ? ", skipped " + report.skipped : ""}.
          {report.reportPath && <> A report was saved as “{report.reportPath.split("/").pop()}” in your Inbox.</>}
        </div>
      )}
    </Modal>
  );
}

export function Welcome({ api, info, onOpened }: { api: Api; info: AppInfo | null; onOpened: () => void }) {
  const [path, setPath] = useState(info?.defaultVaultPath ?? "");
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { if (info?.defaultVaultPath) setPath(info.defaultVaultPath); }, [info]);
  const open = async (p: string, create: boolean) => {
    setError(null);
    try { await api.openVault(p, create); onOpened(); } catch (e) { setError(String(e)); }
  };
  return (
    <div className="welcome">
      <div className="welcome-card glass">
        <img src="/icon.png" alt="" className="about-icon" />
        <Brand size="lg" />
        <p>Choose a folder for your notes. Everything is saved as plain Markdown files you can open in any editor, back up, or sync however you like.</p>
        <div className="pick"><input value={path} onChange={(e) => setPath(e.target.value)} aria-label="Vault folder" />
          <button className="btn ghost small" onClick={async () => { const p = await api.pickFolder("Choose a folder for your vault"); if (p) setPath(p); }}>Browse…</button></div>
        <div className="row-btns center">
          <button className="btn" disabled={!path} onClick={() => void open(path, true)}><Icon name="plus" /> Create vault here</button>
          <button className="btn ghost" onClick={async () => { const p = await api.pickFolder("Open an existing TekNote vault"); if (p) await open(p, false); }}><Icon name="folder" /> Open existing vault</button>
        </div>
        {error && <p className="notice warn">{error}</p>}
      </div>
    </div>
  );
}
