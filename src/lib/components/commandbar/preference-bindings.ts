import { derived, fromStore, get, type Readable } from "svelte/store";
import { devicePrivacy, graphicsReady, networkReady } from "./device-settings";
import { graphicsStatus, setHardwareAcceleration } from "../../stores/graphicsStore";
import { networkStatus, setDohProvider } from "../../stores/networkStore";
import { fetchPrivacySettings, setHttpsOnly, setPopupSetting, setSmartScreen } from "../../services/bridge/privacy-settings";
import * as settings from "../../stores/settingsStore";
import { languagePreference, setLanguage } from "../../i18n";
import { pipWindowShadow, setPipWindowShadow } from "../../stores/pipAppearanceStore";
import { showDownloadsWhenDone, setShowDownloadsWhenDone } from "../../stores/downloadSettingsStore";
import { historyDisplayMode, setHistoryDisplayMode } from "../../stores/historyDisplayStore";
import { webSuggestionsEnabled, setWebSuggestionsEnabled } from "../../stores/webSuggestionsStore";
import { toolbarLocation, setToolbarLocation } from "../../stores/toolbarLocationStore";
import { skipExitReview, setSkipExitReview } from "../../stores/shutdownStore";
import { nightLight, updateNightLight } from "../../stores/nightLightStore";
import { defaultSearchEngine, SEARCH_ENGINES, setDefaultSearchEngine } from "../../stores/searchEngineStore";
import { privacyStats, flipAdblockShield } from "../../stores/privacyStore";
import { currentZoom, setZoomFactor, zoomOrigin } from "../../stores/zoomStore";
import { updateBusy, updateState, setAutoUpdateEnabled } from "../../stores/updatesStore";
import { isTauriRuntime } from "../../services/bridge/runtime";
import { UserError } from "../../services/user-errors.js";
import { performanceState, setPerformanceLevel, setGameMode } from "../../stores/performanceModeStore";

export interface Choice {
  label: string;
  aliases: string[];
  selected: boolean;
  apply: () => Promise<void>;
}
export interface Editor {
  names: string[];
  current: string;
  choices: Choice[];
  range?: { min: number; max: number; unit: string; apply: (n: number) => Promise<void> };
}
type Option<T> = [T, string, string, ...string[]];
type Write<T> = (v: T) => unknown;
type Factory = (pt: boolean) => Editor | undefined;

function binding<T>(store: Readable<T>, write: Write<T>) {
  const state = fromStore(store);
  return {
    read: () => state.current,
    async apply(value: T) {
      if (Object.is(get(store), value)) return;
      const result = await write(value);
      if (result === false || !Object.is(get(store), value)) {
        throw new UserError("storage.failed", "Command preference was not confirmed");
      }
    },
  };
}

function select<T>(names: string[], store: Readable<T>, write: Write<T>, options: Option<T>[], available = () => true): Factory {
  const field = binding(store, write);
  return pt => {
    if (!available()) return;
    const value = field.read();
    const choices = options.map(([v, en, br, ...more]) => ({
      label: pt ? br : en, aliases: [en, br, ...more], selected: v === value, apply: () => field.apply(v),
    }));
    return { names, choices, current: choices.find(c => c.selected)?.label ?? String(value) };
  };
}

function toggle(names: string[], store: Readable<boolean>, write: Write<boolean>, available?: () => boolean) {
  return select(names, store, write, [
    [true, "On", "Ativado", "ativar", "ligar", "mostrar", "enable", "show", "turn on"],
    [false, "Off", "Desativado", "desativar", "desligar", "ocultar", "disable", "hide", "turn off"],
  ], available);
}

function numeric(names: string[], store: Readable<number>, write: Write<number>, min: number, max: number, unit: string, available = () => true): Factory {
  const field = binding(store, write);
  return () => {
    if (!available()) return;
    const value = field.read();
    const apply = async (n: number) => {
      if (!Number.isInteger(n) || n < min || n > max) throw new RangeError("Invalid command value");
      await field.apply(n);
    };
    return { names, current: value + unit, range: { min, max, unit, apply },
      choices: [value - 1, value + 1].filter(n => n >= min && n <= max).map(n => ({
        label: n + unit, selected: false, aliases: [], apply: () => apply(n),
      })) };
  };
}

const display: Option<settings.SettingsDisplayMode>[] = [["popup","Pop-up","Pop-up","popup"],["tab","Tab","Guia","aba"]];
const surface = fromStore(settings.windowSurfaceStyle);
const layout = fromStore(settings.tabLayout);
const origin = fromStore(zoomOrigin);
const updates = fromStore(updateState);
const busy = fromStore(updateBusy);
const native = isTauriRuntime;
const graphics = fromStore(graphicsReady);
const network = fromStore(networkReady);
const privacy = fromStore(devicePrivacy);
const savePrivacy = (write: (enabled: boolean) => Promise<void>) => async (enabled: boolean) => {
  await write(enabled);
  devicePrivacy.set(await fetchPrivacySettings());
};
const paletteNames = ["Grafite", "Oceano", "Violeta", "Esmeralda", "Rosa", "Âmbar"];

export const editors: Record<string, Factory> = {
  "language": select(["idioma","language"], languagePreference, setLanguage, [["system","System","Sistema"],["pt-BR","Português","Português"],["en","English","Inglês"]]),
  "theme-mode": select(["tema","theme","modo","mode"], settings.themeMode, settings.setThemeMode, [["dark","Dark","Escuro"],["light","Light","Claro"]]),
  "color-palette": select(["cor","paleta","palette","color"], settings.colorPalette, settings.setColorPalette, settings.PALETTES.map((p,i) => [p, p[0].toUpperCase()+p.slice(1), paletteNames[i]])),
  "pip-window-shadow": toggle(["sombras","sombra","shadows","shadow"], pipWindowShadow, setPipWindowShadow),
  "night-light": toggle(["luz noturna","night light"], derived(nightLight, n => n.enabled), enabled => updateNightLight({enabled})),
  "window-surface-style": select(["estilo","window style"], settings.windowSurfaceStyle, settings.setWindowSurfaceStyle, [["solid","Solid","Sólido","matte","fosco"],["glass","Glass","Vidro"],["frosted","Ice","Gelo"]]),
  "glass-variant": select(["vidro","glass"], settings.glassVariant, settings.setGlassVariant, [["classic","Classic","Clássico"],["liquid","Liquid","Líquido"]], () => surface.current === "glass"),
  "window-surface-opacity": numeric(["opacidade","opacity"], settings.windowSurfaceOpacity, settings.setWindowSurfaceOpacity, settings.MIN_WINDOW_SURFACE_OPACITY, settings.MAX_WINDOW_SURFACE_OPACITY, "%", () => surface.current !== "solid"),
  "window-surface-blur": numeric(["desfoque janela","window blur"], settings.windowSurfaceBlurPx, settings.setWindowSurfaceBlurPx, 0, settings.MAX_WINDOW_SURFACE_BLUR_PX, "px", () => surface.current !== "solid"),
  "background-blur": numeric(["desfoque","blur"], settings.overlayBlurPx, settings.setOverlayBlurPx, 0, settings.MAX_OVERLAY_BLUR_PX, "px"),
  "browser-layout": select(["guias","abas","tabs","layout"], settings.tabLayout, settings.setTabLayout, [["vertical","Vertical","Vertical","verticais"],["horizontal","Horizontal","Horizontal","horizontais"]]),
  "toolbar-location": select(["barra de ferramentas","toolbar"], toolbarLocation, setToolbarLocation, [["top","Top","Topo"],["sidebar","Sidebar","Lateral"]], () => layout.current === "vertical"),
  "workspace-switcher-display": select(["seletor","switcher"], settings.workspaceSwitcherDisplay, settings.setWorkspaceSwitcherDisplay, [["toolbar","Toolbar","Barra"],["popup","Pop-up","Pop-up"]]),
  "settings-display": select(["configurações em","settings in"], settings.settingsDisplayMode, settings.setSettingsDisplayMode, display, native),
  "history-display": select(["histórico em","history in"], historyDisplayMode, setHistoryDisplayMode, display, native),
  "wide-address-bar": toggle(["barra larga","wide address bar"], settings.wideAddressBar, settings.setWideAddressBar),
  "full-urls": toggle(["urls completas","full urls"], settings.showFullUrls, settings.setShowFullUrls),
  "compact-toolbar": toggle(["barra compacta","compact toolbar"], settings.compactToolbar, settings.setCompactToolbar),
  "rounded-content-frame": toggle(["cantos arredondados","rounded corners"], settings.roundedContentFrame, settings.setRoundedContentFrame),
  "themed-browser-bars": toggle(["barras temáticas","themed bars"], settings.themedBrowserBars, settings.setThemedBrowserBars),
  "forced-dark-pages": toggle(["modo escuro nos sites","dark pages"], settings.forcedDarkPages, settings.setForcedDarkPages),
  "bookmarks-bar": toggle(["favoritos","bookmarks","barra de favoritos"], settings.showBookmarksBar, settings.setShowBookmarksBar),
  "zen-mode": toggle(["zen","modo zen","zen mode"], settings.isZenMode, settings.toggleZenMode),
  "web-suggestions": toggle(["sugestões","suggestions"], webSuggestionsEnabled, setWebSuggestionsEnabled),
  "default-search-engine": select(["busca","pesquisa","search engine"], defaultSearchEngine, setDefaultSearchEngine, SEARCH_ENGINES.map(e => [e.id,e.label,e.label])),
  "site-zoom": numeric(["zoom"], derived(currentZoom, v => Math.round(v*100)), v => setZoomFactor(v/100), 25, 500, "%", () => native() && !!origin.current),
  "resident-limit": numeric(["limite de guias","resident tabs"], settings.residentTabLimit, settings.setResidentTabLimit, 1, 100, "", native),
  "auto-hibernate": select(["hibernação","hibernate"], settings.autoHibernateMode, settings.setAutoHibernateMode, [["off","Off","Desativado","desativar"],["auto","Auto","Automático"],[5,"5 min","5 min","5"],[10,"10 min","10 min","10"],[30,"30 min","30 min","30"]]),
  "hibernate-other-workspaces": toggle(["hibernar outros workspaces"], settings.hibernateOtherWorkspaces, settings.setHibernateOtherWorkspaces),
  "skip-exit-review": toggle(["pular revisão","skip exit review"], skipExitReview, setSkipExitReview),
  "show-downloads-when-done": toggle(["downloads concluídos","completed downloads"], showDownloadsWhenDone, setShowDownloadsWhenDone),
  "ask-download-destination": toggle(["perguntar destino","ask download location"], settings.askDownloadDestination, settings.setAskDownloadDestination),
  "adblock-shield": toggle(["adblock","bloqueador de anúncios"], derived(privacyStats, s => s.shield_enabled), settingsValue => get(privacyStats).shield_enabled === settingsValue ? undefined : flipAdblockShield(), native),
  "hardware-acceleration": toggle(["gpu","aceleração de hardware"], derived(graphicsStatus, state => state.enabled), setHardwareAcceleration, () => graphics.current),
  "doh": select(["dns","doh"], derived(networkStatus, state => state.dohProvider), setDohProvider,
    [[null,"Off","Desativado","desativar"],["cloudflare","Cloudflare","Cloudflare"],["google","Google","Google"]], () => network.current),
  "https-only": toggle(["https","somente https"], derived(devicePrivacy, p => !!p?.https_only), savePrivacy(setHttpsOnly), () => !!privacy.current),
  "popup-setting": toggle(["popups","pop-ups"], derived(devicePrivacy, p => !!p?.allow_popups), savePrivacy(setPopupSetting), () => !!privacy.current),
  "smart-screen": toggle(["smartscreen"], derived(devicePrivacy, p => !!p?.smart_screen_enabled), savePrivacy(setSmartScreen), () => !!privacy.current?.smart_screen_supported),
  "auto-update": toggle(["atualizações automáticas","auto updates"], derived(updateState, s => s.auto_update), setAutoUpdateEnabled, () => native() && !busy.current && updates.current.status !== "installing"),
  "performance-level": select(["desempenho","performance"], derived(performanceState, s => s.level), setPerformanceLevel, [["off","Off","Desativado"],["performance","Performance","Desempenho"],["ultra","Ultra","Ultra"]]),
  "game-mode": toggle(["modo jogo","game mode"], derived(performanceState, s => s.gameMode), setGameMode),
};

for (const app of ["whatsapp","discord","chatgpt"] as const) {
  editors[app+"-display-mode"] = select<settings.WebAppDisplayMode>([app], derived(settings.webAppDisplayModes, modes => modes[app]),
    mode => settings.setWebAppDisplayMode(app, mode), [["popover","Pop-up","Pop-up"],["side_panel","Side panel","Lateral"]]);
}
