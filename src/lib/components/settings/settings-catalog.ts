import { type SettingsCategory } from "../../stores/settingsStore";
import { SHORTCUT_DEFINITIONS } from "../../stores/shortcutsStore";
import { festiveAvailable } from "../../services/festive-season.js";
import { safeStorage } from "../../services/storage.js";

export const categories: {
  id: SettingsCategory;
  icon: string;
  label: string;
}[] = [
    { id: "whats_new", icon: "sparkles", label: "What's New" },
    { id: "appearance_layout", icon: "monitor", label: "Appearance & Layout" },
    { id: "search_navigation", icon: "search", label: "Search & Navigation" },
    { id: "workspaces", icon: "palette", label: "Workspaces & Theme" },
    { id: "performance_privacy", icon: "rocket", label: "Performance" },
    { id: "privacy_security", icon: "shield", label: "Privacy & Security" },
    { id: "profiles", icon: "user", label: "Profiles" },
    { id: "passwords", icon: "lock", label: "Autofill & Passwords" },
    { id: "downloads", icon: "download", label: "Downloads" },
    { id: "shortcuts", icon: "keyboard", label: "Keyboard Shortcuts" },
    { id: "updates", icon: "↻", label: "About & Updates" },
    { id: "changelog", icon: "books", label: "Changelog" },
    { id: "diagnostics", icon: "◷", label: "Local Diagnostics" },
    { id: "data_backup", icon: "⇩", label: "Data & Backup" },
  ];

export type SearchEntry = {
  id: string;
  title: string;
  description: string;
  category: SettingsCategory;
  targetId: string;
  keywords?: string;
};

export const searchableSettings: SearchEntry[] = [
  { id: "settings-display", title: "Settings display", description: "Choose whether settings open in a pop-up or a browser tab.", category: "appearance_layout", targetId: "setting-settings-display", keywords: "settings display popup tab configurações exibição guia" },
  { id: "history-display", title: "History display", description: "Choose whether History opens in a pop-up or in a browser tab.", category: "appearance_layout", targetId: "setting-history-display", keywords: "history display popup tab histórico exibição guia" },
  {id:"pip-window-shadow",title:"Window shadows",description:"Show shadows around pop-ups, menus and the floating video window.",category:"appearance_layout",targetId:"setting-pip-window-shadow",keywords:"pip picture in picture floating video window shadow sombra janela video flutuante"},
  {id:"pip-player-mode",title:"Floating video player",description:"Choose between Spark's custom floating video player and the browser engine's native Picture-in-Picture.",category:"appearance_layout",targetId:"setting-pip-player-mode",keywords:"pip picture in picture floating video player native spark nitidez video flutuante nativo"},
  {id:"whatsapp-display-mode",title:"WhatsApp Display",description:"Choose a compact popover or a side panel that resizes the page.",category:"appearance_layout",targetId:"setting-whatsapp-display-mode",keywords:"whatsapp popover compact side panel layout janela painel lateral compacto"},
  {id:"discord-display-mode",title:"Discord Display",description:"Choose a compact popover or a side panel that resizes the page.",category:"appearance_layout",targetId:"setting-discord-display-mode",keywords:"discord popover compact side panel layout janela painel lateral compacto"},
  {id:"chatgpt-display-mode",title:"ChatGPT Display",description:"Choose a compact popover or a side panel that resizes the page.",category:"appearance_layout",targetId:"setting-chatgpt-display-mode",keywords:"chatgpt popover compact side panel layout janela painel lateral compacto"},
  { id: "theme-mode", title: "Theme Mode", description: "Choose between dark and light appearance.", category: "appearance_layout", targetId: "setting-theme-mode", keywords: "theme dark light modo tema escuro claro appearance aparencia" },
  { id: "color-palette", title: "Color palette", description: "Choose the accent colors of the browser.", category: "appearance_layout", targetId: "setting-color-palette", keywords: "color palette accent theme blue violet green rose amber graphite cor paleta cores azul roxo verde rosa laranja grafite" },
  // Hidden until the festive seasons are released (or tried with their preview switch).
  ...(festiveAvailable(key => safeStorage.getItem(key)) ? [<SearchEntry>{ id: "festive-seasons", title: "Festive seasons", description: "Christmas, New Year, Halloween and Easter colors, decoration and new tab background.", category: "appearance_layout", targetId: "setting-festive-seasons", keywords: "festive season holiday christmas new year halloween easter decoration snow theme época festiva feriado natal ano novo páscoa decoração neve tema" }] : []),
  { id: "night-light", title: "Night light", description: "Darken the Spark window on the schedule you choose, with your own tone.", category: "appearance_layout", targetId: "setting-night-light", keywords: "night light dim darken brightness eyes blue light warm tint schedule luz noturna escurecer brilho tela clara olhos luz azul tonalidade horário filtro" },
  { id: "toolbar-location", title: "Address bar and buttons", description: "With vertical tabs, keep the address bar and buttons at the top or move them into the sidebar.", category: "appearance_layout", targetId: "setting-toolbar-location", keywords: "address bar buttons sidebar vertical top toolbar barra de endereço botões lateral topo" },
  { id: "wide-address-bar", title: "Wide Address Bar", description: "Use all available toolbar space for the address bar.", category: "appearance_layout", targetId: "setting-wide-address-bar", keywords: "wide large address bar omnibox largura barra endereço" },
  { id: "full-urls", title: "Always Show Full URLs", description: "Keep the protocol and www visible when the address bar is idle.", category: "appearance_layout", targetId: "setting-full-urls", keywords: "url urls protocol https www complete completo endereço" },
  { id: "forced-dark-pages", title: "Dark Mode for Websites", description: "Darken websites that are light. Pages that are already dark are left alone.", category: "appearance_layout", targetId: "setting-forced-dark-pages", keywords: "dark mode websites force escuro modo sites claros branco night noturno invert" },
  { id: "compact-toolbar", title: "Compact Toolbar", description: "Use the smaller toolbar dimensions.", category: "appearance_layout", targetId: "setting-compact-toolbar", keywords: "compact density small toolbar modo compacto barra" },
  { id: "rounded-content-frame", title: "Rounded Content Corners", description: "Show or hide the frame around the main WebView area.", category: "appearance_layout", targetId: "setting-rounded-content-frame", keywords: "rounded corners border frame webview cantos arredondados borda moldura" },
  { id: "data-backup", title: "Data & Backup", description: "Export or merge a local backup.", category: "data_backup", targetId: "backup-heading", keywords: "backup import export restore data dados importar exportar restaurar sync sincronizacao google drive onedrive mega pendrive webdav" },
  { id: "updates", title: "About & Updates", description: "Check for signed releases and choose Stable or Beta.", category: "updates", targetId: "updates-heading", keywords: "version upgrade update github release channel stable beta" },
  { id: "whats-new", title: "What's New", description: "Try the newest settings introduced in recent Spark releases right here.", category: "whats_new", targetId: "whats-new-heading", keywords: "whats new novidades release features opções novas lumen ultra desempenho multi profile" },
  { id: "changelog", title: "Changelog", description: "Read what is new and what was fixed in each version of Spark.", category: "changelog", targetId: "changelog-heading", keywords: "changelog release notes what is new novelties novidades notas de versão versions history histórico changes mudanças" },
  { id: "auto-update", title: "Automatic updates", description: "Download updates in the background and install them the next time Spark opens.", category: "updates", targetId: "setting-auto-update", keywords: "automatic update auto upgrade install restart background atualização automática atualizar reiniciar" },
  { id: "passwords", title: "Passwords", description: "Save logins in an encrypted vault protected by a master password.", category: "passwords", targetId: "passwords-heading", keywords: "password passwords vault manager master key recovery login credentials senha senhas cofre gerenciador de senhas mestra chave recuperação logins credenciais" },
  { id: "site-permissions", title: "Site Permissions", description: "Control saved camera, microphone, location and notification decisions.", category: "privacy_security", targetId: "site-permissions-heading", keywords: "origin camera microphone location notifications allow block ask" },
  { id: "clear-local-history", title: "Clear local browsing history", description: "Delete the browser's local navigation history without changing site data.", category: "privacy_security", targetId: "clear-local-history", keywords: "history delete clear visited sites recently closed" },
  { id: "history-retention", title: "Local history retention", description: "Choose how long local browsing history is kept.", category: "privacy_security", targetId: "setting-history-retention", keywords: "history retention expire month months forever" },
  { id: "popup-setting", title: "Pop-ups", description: "Allow web pages to open links in new browser tabs.", category: "privacy_security", targetId: "setting-popup-policy", keywords: "popup pop-ups windows new tab block allow" },
  { id: "doh", title: "DNS over HTTPS", description: "Look up site names through a secure DNS server so the network cannot read or change them.", category: "privacy_security", targetId: "setting-network-doh", keywords: "dns doh secure dns https cloudflare google resolver privacidade dns seguro" },
  { id: "https-only", title: "HTTPS-only mode", description: "Open the secure version of every site and ask before continuing over HTTP.", category: "privacy_security", targetId: "setting-network-https", keywords: "https only http secure upgrade insecure connection somente https seguro conexao" },
  { id: "auto-error-report", title: "Send error reports automatically", description: "Send the developer the details when Spark fails or freezes.", category: "privacy_security", targetId: "setting-auto-error-report", keywords: "diagnostics crash errors telemetry report automatic privacy" },
  { id: "smart-screen", title: "Microsoft Defender SmartScreen", description: "Use WebView2 reputation checking for phishing and malware protection.", category: "privacy_security", targetId: "setting-smart-screen", keywords: "safe browsing dangerous sites phishing malware reputation windows" },
  { id: "site-search", title: "Site Search Shortcuts", description: "Configure keyword searches for websites.", category: "search_navigation", targetId: "site-search-heading", keywords: "keyword template custom search" },
  { id: "hardware-acceleration", title: "Hardware acceleration", description: "Use the graphics card to draw pages and video; restart to apply.", category: "performance_privacy", targetId: "setting-hardware-acceleration", keywords: "gpu graphics acceleration hardware video rendering flicker blank white screen aceleracao placa de video" },
  { id: "hibernate-other-workspaces", title: "Hibernate other workspaces", description: "Put the tabs of the workspaces you are not in to sleep a few seconds after switching. Playing, edited and pinned tabs stay awake.", category: "performance_privacy", targetId: "setting-hibernate-other-workspaces", keywords: "hibernate sleep workspace workspaces tabs memory switch hibernar dormir abas outros workspaces memória trocar" },
  { id: "resident-limit", title: "Resident Tab Limit", description: "Choose how many eligible WebViews stay awake.", category: "performance_privacy", targetId: "setting-resident-limit", keywords: "memory ram lru pinned forms media downloads" },
  { id: "local-diagnostics", title: "Local Diagnostics", description: "Inspect IPC timings, failures and session rows written.", category: "diagnostics", targetId: "diagnostics-heading", keywords: "performance latency p95 metrics database" },
  {
    id: "browser-layout",
    title: "Browser Layout",
    description: "Choose a horizontal browser layout or a vertical sidebar layout.",
    category: "appearance_layout",
    targetId: "setting-browser-layout",
    keywords: "horizontal vertical tabs sidebar workspaces bookmarks",
  },
  {
    id: "themed-browser-bars",
    title: "Apply window style to browser bars",
    description: "Use the selected window background on the tab, address and action bars.",
    category: "appearance_layout",
    targetId: "setting-themed-browser-bars",
    keywords: "tabs address search actions sidebar glass ice matte guias abas pesquisa endereços ações lateral vidro líquido gelo fosco",
  },
  {
    id: "background-blur",
    title: "Background Blur",
    description: "Control the blur intensity behind browser overlays.",
    category: "appearance_layout",
    targetId: "setting-background-blur",
    keywords: "overlay intensity transparency glass 0 24 px",
  },
  {
    id: "bookmarks-bar",
    title: "Bookmarks Bar",
    description: "Show or hide the horizontal bookmarks bar below the address bar.",
    category: "appearance_layout",
    targetId: "setting-bookmarks-bar",
    keywords: "favorites show hide visibility toolbar horizontal",
  },
  {
    id: "workspace-switcher-display",
    title: "Workspace Switcher Display",
    description: "Choose bar buttons or a floating Alt picker for switching workspaces.",
    category: "appearance_layout",
    targetId: "setting-workspace-switcher-display",
    keywords: "workspaces toolbar buttons popup floating window alt hold presentation",
  },
  {
    id: "zen-mode",
    title: "Zen / Focus Mode",
    description: "Hide browser controls so websites use the full viewport.",
    category: "appearance_layout",
    targetId: "setting-zen-mode",
    keywords: "fullscreen focus ctrl shift z",
  },
  {
    id: "default-browser",
    title: "Default browser",
    description: "Use Spark to open HTTP and HTTPS links clicked in other apps.",
    category: "search_navigation",
    targetId: "setting-default-browser",
    keywords: "default browser navegador padrao http https links system sistema windows linux",
  },
  {
    id: "default-search-engine",
    title: "Default Search Engine",
    description: "Used when typing search queries in the Omnibox.",
    category: "search_navigation",
    targetId: "setting-default-search-engine",
    keywords: "search omnibox web engine google duckduckgo bing brave startpage ecosia qwant yahoo mojeek kagi buscador",
  },
  {
    id: "web-suggestions",
    title: "Search suggestions",
    description: "Send what you type in the address bar to your search engine to get suggested searches. On by default, and never used in private windows.",
    category: "search_navigation",
    targetId: "setting-web-suggestions",
    keywords: "address bar omnibox autocomplete suggestions typing privacy sugestões barra de endereço digitar autocompletar",
  },
  {
    id: "workspace-profile",
    title: "Workspace Identity & Theme",
    description: "Choose a workspace to edit its name, emoji, colors, or manage profiles.",
    category: "workspaces",
    targetId: "setting-workspace-profiles",
    keywords: "workspaces personal work study gaming name rename emoji icon theme primary secondary accent colors create delete",
  },
  {
    id: "adblock-shield",
    title: "Privacy Shield",
    description: "Block ad domains and trackers at the network and DOM layers.",
    category: "privacy_security",
    targetId: "setting-adblock-shield",
    keywords: "privacy ads trackers block protection",
  },
  {
    id: "auto-hibernate",
    title: "Auto-Hibernate Inactive Tabs",
    description: "Choose 5, 10, or 30 minutes, adaptive Auto mode, or turn automatic hibernation Off.",
    category: "performance_privacy",
    targetId: "setting-auto-hibernate",
    keywords: "performance memory ram 5m 10m 30m auto frequent frequently used 7 days 5 hours disabled off",
  },
  { id: "hibernate-exceptions", title: "Hibernation exceptions", description: "Keep selected domains and subdomains out of automatic hibernation.", category: "performance_privacy", targetId: "setting-hibernation-exceptions", keywords: "performance memory ram domain exclude exception" },
  { id: "skip-exit-review", title: "Skip the close confirmation", description: "Close without asking when only media or resumable transfers are open.", category: "performance_privacy", targetId: "setting-skip-exit-review", keywords: "close exit quit confirm dialog warning dont show again fechar sair confirmacao aviso" },
  { id: "app-lock", title: "App lock", description: "Ask for a password, Windows Hello or the vault master password every time a profile opens.", category: "profiles", targetId: "setting-app-lock", keywords: "lock password pin hello windows open start protect block senha bloqueio bloquear abrir proteger pin" },
  { id: "profiles", title: "Profiles", description: "Create separate profiles with their own history, logins and settings, and open them in their own windows.", category: "profiles", targetId: "profiles-heading", keywords: "profile profiles account user switch multiple separate create perfil perfis conta usuario trocar varios separados criar" },
  { id: "download-location", title: "Download location", description: "Choose the folder where downloads are saved.", category: "downloads", targetId: "setting-download-location", keywords: "download folder path directory save location change pasta local alterar" },
  { id: "show-downloads-when-done", title: "Show downloads when they finish", description: "Open the downloads panel when a download completes.", category: "downloads", targetId: "setting-show-downloads-when-done", keywords: "download complete finished panel show open concluído mostrar" },
  { id: "ask-download-destination", title: "Ask download location", description: "Choose a destination before each download starts.", category: "downloads", targetId: "setting-download-destination", keywords: "download save folder path location" },
  { id: "download-security", title: "Download security", description: "Choose how Spark handles risky file types.", category: "downloads", targetId: "setting-download-security", keywords: "download security risky executable block allow keep discard segurança risco bloquear permitir manter descartar" },
  { id: "site-zoom", title: "Page zoom", description: "Reset page zoom", category: "search_navigation", targetId: "zoom-heading", keywords: "zoom origin site scale" },
  ...SHORTCUT_DEFINITIONS.map((shortcut) => ({
    id: `setting-${shortcut.id}`,
    title: shortcut.label,
    description: shortcut.description,
    category: "shortcuts" as const,
    targetId: `shortcut-${shortcut.id}`,
    keywords: "keyboard shortcut",
  })),
];
