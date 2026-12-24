import { describe, expect, it } from "vitest";
import { contrastRatio, DEFAULT_SETTINGS, formatHotkey, normalizeSettings, resolveTheme, THEMES, applyTheme, BRAND, themeKey } from "./theme";

describe("settings defaults", () => {
  it("are safe and match the brief", () => {
    const s = normalizeSettings({});
    expect(s.theme).toBe("ember");
    expect(s.updateCheck).toBe(false);
    expect(s.hotkey).toBe("Ctrl+Alt+Shift+N");
    expect(s.fontSize).toBe(15);
    expect(s).toEqual(DEFAULT_SETTINGS);
  });
  it("clamps bad values and rejects junk colours", () => {
    const s = normalizeSettings({ fontSize: 99, theme: "nope", updateCheck: "yes" as unknown as boolean, custom: { text: "red", accent: "#ABCDEF", background: null, button: null } });
    expect(s.fontSize).toBe(30);
    expect(s.theme).toBe("ember");
    expect(s.updateCheck).toBe(false);
    expect(s.custom.text).toBeNull();
    expect(s.custom.accent).toBe("#abcdef");
    expect(normalizeSettings({ fontSize: 2 }).fontSize).toBe(11);
  });
});

describe("themes", () => {
  it("every preset has readable text and button labels", () => {
    for (const [name, t] of Object.entries(THEMES)) {
      expect(contrastRatio(t.vars.text, t.vars.bg2), name).toBeGreaterThanOrEqual(7);
      expect(contrastRatio(t.vars.muted, t.vars.bg2), name).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(t.vars.buttonText, t.vars.button), name).toBeGreaterThanOrEqual(4.5);
    }
  });
  it("custom colours override the preset", () => {
    const v = resolveTheme(normalizeSettings({ custom: { text: "#ffffff", accent: "#00ff00", background: "#102030", button: "#ffee00" } }));
    expect(v.text).toBe("#ffffff");
    expect(v.accent).toBe("#00ff00");
    expect(v.bg2).toBe("#102030");
    expect(v.button).toBe("#ffee00");
    expect(contrastRatio(v.buttonText, v.button)).toBeGreaterThanOrEqual(4.5);
  });
  it("a light custom background flips text to dark", () => {
    const v = resolveTheme(normalizeSettings({ custom: { text: null, accent: null, background: "#f5f0e6", button: null } }));
    expect(v.light).toBe(true);
    expect(contrastRatio(v.text, v.bg2)).toBeGreaterThanOrEqual(7);
  });
  it("applies CSS variables and font size to the root", () => {
    const el = document.createElement("div");
    applyTheme(normalizeSettings({ fontSize: 22 }), el);
    expect(el.style.fontSize).toBe("22px");
    expect(el.style.getPropertyValue("--accent").toUpperCase()).toBe(BRAND.gold);
  });
});

describe("Ember and Jungle presets", () => {
  it("the default is labelled plain Ember, and old saved names still load", () => {
    expect(THEMES.ember.label).toBe("Ember");
    expect(themeKey("TekTribe Ember")).toBe("ember");
    expect(themeKey("ember")).toBe("ember");
    expect(themeKey("Ember")).toBe("ember");
    expect(themeKey("Jungle")).toBe("jungle");
    expect(themeKey(42)).toBe("ember");
    expect(normalizeSettings({ theme: "TekTribe Ember" }).theme).toBe("ember");
  });
  it("Jungle uses the requested colours", () => {
    const v = THEMES.jungle.vars;
    expect(THEMES.jungle.label).toBe("Jungle");
    expect(v.text).toBe("#ffffff");
    expect(v.accent).toBe("#55ff00");
    expect(v.bg3).toBe("#00aa00");
    expect(v.button).toBe("#00ff7f");
    expect(contrastRatio(v.buttonText, v.button)).toBeGreaterThanOrEqual(7);
  });

  it("switching to a preset with DEFAULT_SETTINGS.custom clears stale custom overrides", () => {
    const withCustom = normalizeSettings({ theme: "jungle", custom: { text: "#ffffff", accent: "#005500", background: "#00aa00", button: "#00ff7f" } });
    const switched = normalizeSettings({ ...withCustom, theme: "ember", custom: DEFAULT_SETTINGS.custom });
    expect(switched.theme).toBe("ember");
    expect(switched.custom).toEqual({ text: null, accent: null, background: null, button: null });
    expect(resolveTheme(switched).bg2).toBe(THEMES.ember.vars.bg2);
  });

  it("accent text is readable in every preset, even Jungle's bright #55FF00 accent", () => {
    for (const [name, t] of Object.entries(THEMES)) {
      const v = resolveTheme(normalizeSettings({ theme: name }));
      expect(v.accent, name).toBe(t.vars.accent);
      expect(contrastRatio(v.accentText!, v.bg2), name).toBeGreaterThanOrEqual(4.5);
    }
    expect(resolveTheme(normalizeSettings({ theme: "ember" })).accentText).toBe(BRAND.gold);
  });
});

describe("hotkey capture", () => {
  it("formats combos in a stable order", () => {
    expect(formatHotkey({ key: "n", code: "KeyN", ctrlKey: true, altKey: true, shiftKey: true, metaKey: false })).toBe("Ctrl+Alt+Shift+N");
    expect(formatHotkey({ key: "Shift", code: "ShiftLeft", ctrlKey: false, altKey: false, shiftKey: true, metaKey: false })).toBeNull();
    expect(formatHotkey({ key: "j", code: "KeyJ", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false })).toBeNull();
    expect(formatHotkey({ key: "F9", code: "F9", ctrlKey: true, altKey: false, shiftKey: false, metaKey: true })).toBe("Ctrl+Super+F9");
  });
});
