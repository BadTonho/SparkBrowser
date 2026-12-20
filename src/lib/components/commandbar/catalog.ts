import { contextActions } from "./context-actions";
import { supportsWebApps, WEB_APPS } from "../../services/web-apps";
import type { CommandItem, TabItem } from "../../types/browser";
import { categories, searchableSettings, type SearchEntry } from "../settings/settings-catalog";
import { SHORTCUT_DEFINITIONS, shortcutLabel } from "../../stores/shortcutsStore";
import { looksNumeric, matchScore, parseChange } from "../../services/command-intent.js";
import { editors, type Editor } from "./preference-bindings";
import { tr } from "../../i18n";
import { closeCommandBar } from "../../stores/commandBarStore";
import { openSettingsModal, requestedSetting, setActiveSettingsCategory } from "../../stores/settingsStore";

export type Page = { id: string; title: string; query: string };
interface Context {
  pt: boolean;
  label: (s: string) => string;
  enter: (id: string, title: string) => void;
  back: () => void;
  apply: (title: string, value: string, save: () => Promise<void>) => Promise<void>;
  shortcut: (id: string, key?: string) => void;
  active?: TabItem;
  privateWindow: boolean;
  vertical: boolean;
  canZoom: boolean;
}
type Result = CommandItem & { score: number; group: string };
const groups = ["tabs", "web", "workspace", "tools"] as const;
const aliases: Record<string,string> = {
  "history": "histórico history abrir histórico",
  "downloads": "downloads baixar gerenciador",
  "site-zoom": "zoom da página",
  "theme-mode": "tema claro escuro",
  "bookmarks-bar": "barra favoritos bookmarks",
  "background-blur": "desfoque fundo",
  "workspace-profile": "criar editar workspace perfil",
  "private-window": "nova janela privada anônima incógnito incognito",
  "new-window": "nova janela", "new-tab": "nova aba nova guia",
  "close-tab": "fechar guia aba", "reopen-tab": "reabrir aba guia",
  "reload-tab": "recarregar atualizar página", "navigate-back": "voltar",
  "navigate-forward": "avançar", "toggle-pip": "pip vídeo flutuante",
  "focus-address": "endereço pesquisar", "quit": "sair fechar navegador",
  "clear-local-history": "limpar histórico apagar histórico clear history",
  "data-backup": "exportar importar restaurar backup",
  "tab-search": "pesquisar abas guias", "settings": "configurações opções preferências",
};
const extra = [
  ["language","language"], ["window-surface-style","style"], ["glass-variant","variant"],
  ["window-surface-opacity","opacity"], ["window-surface-blur","blur"],
  ["performance-level","level"], ["game-mode","game"],
] as const;
const entries: SearchEntry[] = [...searchableSettings, ...extra.map(([id,key]): SearchEntry => ({
  id, title: tr(`commandbar.${key}`), description: "", targetId: "setting-"+id,
  category: key === "level" || key === "game" ? "performance_privacy" : "appearance_layout",
}))];

async function openEntry(entry: SearchEntry) {
  await closeCommandBar(false);
  setActiveSettingsCategory(entry.category);
  requestedSetting.set(entry.id);
  try { await openSettingsModal(); }
  catch (error) { requestedSetting.set(null); throw error; }
}

function groupOf(id: string) {
  if (/workspace/.test(id)) return "workspace";
  if (/zoom|navigate|focus-address|edit-url|reload|pip|site-permissions|adblock/.test(id)) return "web";
  if (/tools|history|download|settings|diagnostics|site-search|closed-tabs/.test(id)) return "tools";
  return "tabs";
}

function pageItem(ctx: Context, id: string, title: string, icon = "settings", subtitle = tr("commandbar.browse")): CommandItem {
  return { id: "browse-"+id, title, subtitle, badge: "›", icon, action: () => ctx.enter(id,title) };
}

function picker(ctx: Context, entry: SearchEntry, title: string, editor: Editor, query: string): CommandItem[] {
  const { range, choices } = editor;
  const rows: CommandItem[] = [];
  const hint = range ? tr("commandbar.range")+" · "+range.min+"–"+range.max+range.unit : "";
  if (range && query.trim()) {
    const value = parseChange("value "+query, ["value"], [], range.unit)?.number;
    if (value === undefined || value < range.min || value > range.max) {
      return [{ id:"invalid-number", title:hint, subtitle:title, icon:"settings", badge:editor.current, action:() => {} }];
    }
    return [{ id:"apply-number", title:title+" → "+value+range.unit, subtitle:hint, icon:"settings",
      badge:tr("commandbar.apply"), action:() => ctx.apply(title,value+range.unit,() => range.apply(value)) }];
  }
  for (const [i, choice] of choices.entries()) {
    if (matchScore(query, choice.label, choice.aliases.join(" ")) < 0) continue;
    rows.push({ id:"choice-"+entry.id+"-"+i, title:choice.label, subtitle:hint || title, icon:choice.selected ? "✓" : "settings",
      badge:choice.selected ? tr("commandbar.current") : tr("commandbar.apply"),
      action:() => ctx.apply(title,choice.label,choice.apply) });
  }
  if (!query && searchableSettings.includes(entry)) rows.push({id:"open-setting", title:tr("commandbar.open"), subtitle:title,
    icon:"settings",badge:"↗",action:() => openEntry(entry)});
  return rows;
}

export function catalog(ctx: Context, page: string, query: string, commands: CommandItem[], dynamic: CommandItem[]) {
  const all = tr("commandbar.all"), settings = tr("commandbar.settings");
  const roots = [pageItem(ctx,"actions",all,"zap"),pageItem(ctx,"settings",settings)];
  const labels = new Map(categories.map(c => [c.id,ctx.label(c.label)]));
  if (!query && page === "settings") return categories.map(c => pageItem(ctx, "category-"+c.id, ctx.label(c.label), c.icon));
  if (!query && page === "actions") return [...groups.map(g => pageItem(ctx,"group-"+g,tr(`commandbar.${g}`),"zap")),roots[1]];
  const results: Result[] = [];
  const add = (item: CommandItem, group: string, keys = "", score = matchScore(query,item.title,keys,item.subtitle)) => {
    if (score >= 0) results.push({ ...item, group, score });
  };
  if (page === "group-workspace") {
    add(pageItem(ctx,"category-workspaces",labels.get("workspaces")!,"palette"),"workspace","editar criar workspace");
  }
  if (page === "confirm-quit" || page === "confirm-close-tab") {
    const id = page.slice(8);
    return [{id:"cancel",title:tr("commandbar.cancel"),icon:"↩",subtitle:"Esc",badge:"",action:ctx.back},
      {id:"confirm",title:tr("commandbar.confirm"),icon:"✓",subtitle:ctx.label(SHORTCUT_DEFINITIONS.find(d => d.id === id)!.label),
        badge:"Enter",action:async () => {await closeCommandBar();ctx.shortcut(id);}}];
  }
  if (!page && !query) return roots;
  if (!page && query) for (const item of roots) add(item,"root",item === roots[0] ? "ações actions comandos commands" : "settings configurações");
  if (!page || page === "settings" || page === "actions" || page.startsWith("category-") || page.startsWith("edit-") || page === "matches") {
    for (const entry of entries) {
      if (!supportsWebApps && WEB_APPS.some(app => entry.id === app.id+"-display-mode")) continue;
      if (page.startsWith("category-") && page !== "category-"+entry.category) continue;
      if (page.startsWith("edit-") && page !== "edit-"+entry.id) continue;
      const extraKey = extra.find(([id]) => id === entry.id)?.[1];
      const title = extraKey ? tr(`commandbar.${extraKey}`) : ctx.label(entry.title);
      const editor = editors[entry.id]?.(ctx.pt);
      if (!editor && extraKey) continue;
      if (entry.id === "site-zoom" && !editor && looksNumeric(query, ["zoom"])) {
        return [{ id:"zoom-unavailable", title, subtitle:tr("commandbar.unavailable"), badge:"—", icon:"settings", action:() => openEntry(entry) }];
      }
      if (page.startsWith("edit-") && editor) return picker(ctx,entry,title,editor,query);
      const names = [entry.title, title, ...(editor?.names ?? [])];
      const attemptedNumber = editor?.range && looksNumeric(query,names);
      const change = editor && query ? parseChange(query, names, editor.choices, editor.range?.unit) : null;
      const choice = change?.index !== undefined ? editor?.choices[change.index] : undefined;
      const n = change?.number, range = editor?.range;
      const validNumber = range && n !== undefined && n >= range.min && n <= range.max;
      const value = choice?.label ?? (validNumber ? n+range.unit : undefined);
      const category = labels.get(entry.category)!;
      const binding = entry.targetId.startsWith("shortcut-") ? shortcutLabel(entry.targetId.slice(9)) : "";
      const description = ctx.label(entry.description);
      const desc = ctx.pt && description === entry.description ? tr("commandbar.open") : description;
      const score = change ? 120 : attemptedNumber ? 110 : matchScore(query,title,[...names,aliases[entry.id],entry.keywords,binding].join(" "),desc+" "+entry.description+" "+category);
      const invalid = (change || attemptedNumber) && !value && range;
      add({
        id:"pref-"+entry.id, title:value ? title+" → "+value : title,
        subtitle:invalid ? tr("commandbar.range")+" · "+invalid.min+"–"+invalid.max+invalid.unit :
          editor ? category+" · "+tr("commandbar.current")+" · "+editor.current : category+" · "+desc,
        badge:value ? tr("commandbar.apply") : binding || (editor ? editor.current : "↗"),
        icon:entry.category === "shortcuts" ? "keyboard" : "settings",
        action:() => {
          if (!editor) return openEntry(entry);
          if (value && choice) return ctx.apply(title,value,choice.apply);
          if (validNumber) return ctx.apply(title,n+range.unit,() => range.apply(n));
          if (invalid) return;
          ctx.enter("edit-"+entry.id,title);
        },
      },"settings","",entry.category === "shortcuts" && query && score > 0 ? score-15 : score);
    }
    if (page === "settings" || page.startsWith("category-") || page.startsWith("edit-")) return results.sort((a,b)=>b.score-a.score);
  }
  // Equivalent shortcuts already have a command, a tab or a workspace row.
  const represented = new Set(["command-bar","edit-url","workspace-picker","switch-workspaces","switch-tabs","reopen-tab","reload-tab","history","downloads","settings","sidebar","zen"]);
  for (const def of SHORTCUT_DEFINITIONS) {
    const id = def.id;
    if (!ctx.active && ["close-tab","move-tab-up","move-tab-down","toggle-pip"].includes(id)) continue;
    if (represented.has(id) || id.endsWith("-ctrl-shift") || (ctx.privateWindow && ["private-window","new-window","quit"].includes(id))) continue;
    if (!ctx.canZoom && id.startsWith("zoom-")) continue;
    const title = ctx.label(def.label);
    const detail = ctx.label(def.description);
    const group = groupOf(id);
    add({id:"cmd-"+id,title,subtitle:ctx.pt && detail === def.description ? tr(`commandbar.${group}`) : detail,badge:shortcutLabel(id),icon:"zap",
      action:async () => {
        if (id === "quit" || id === "close-tab") return ctx.enter("confirm-"+id,title);
        await closeCommandBar(); ctx.shortcut(id);
      }},group,def.label+" "+(aliases[id] ?? ""));
  }
  for (const item of contextActions(ctx.active)) add(item,item.group,item.keywords);
  for (const item of commands) {
    if (item.id === "cmd-toggle-sidebar" && !ctx.vertical) continue;
    if (item.id === "cmd-adblock" && !editors["adblock-shield"](ctx.pt)) continue;
    const key = item.id.slice(4);
    const term = query.trim().toLowerCase();
    const exact = key === "history" ? ["history","histórico","historico"].includes(term) : key === "downloads" && term === "downloads";
    add(item,groupOf(key),aliases[key] ?? "",exact ? 105 : undefined);
  }
  const shortcuts = tr("commandbar.shortcuts");
  add(pageItem(ctx,"category-shortcuts",shortcuts,"keyboard"),"tools","configurar atalhos configure shortcuts",
    /^(atalhos|shortcuts)$/i.test(query.trim()) ? 105 : matchScore(query,shortcuts,"configurar atalhos configure shortcuts"));
  for (const item of dynamic) {
    if (item.id.startsWith("ws-")) add(item,"workspace");
    if (item.id.startsWith("switch-")) add(item,"tabs");
  }
  const sorted = results.filter(item => !page.startsWith("group-") || page === "group-"+item.group).sort((a,b) => b.score-a.score);
  if (page) return sorted;
  // The global list shares space with tabs, saved items and navigation.
  const matches = sorted.filter(item => !item.id.startsWith("ws-") && !item.id.startsWith("switch-"));
  if (matches.length > 4) return [...matches.slice(0,3),pageItem(ctx,"matches",tr("commandbar.more"),"search",query)];
  return matches;
}
