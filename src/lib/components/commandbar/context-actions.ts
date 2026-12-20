import { tr } from "../../i18n";
import type { CommandItem, TabItem } from "../../types/browser";
import { addEphemeralTab, toggleTabPin } from "../../stores/browserStore";
import { openBookmarkEditor, openBookmarkFolderManager, openCreateBookmarkFolder } from "../../stores/persistenceStore";
import { openReaderMode } from "../../stores/readerStore";
import { openQrCode } from "../../stores/qrCodeStore";
import { toggleTabMute } from "../../stores/mediaStore";
import { openVideoDownload } from "../../stores/videoDownloadStore";
import { openResourcesPanel } from "../../stores/resourcesPopoverStore";
import { openPrivacy } from "../../stores/privacyPopoverStore";
import { openExtensionsPanel } from "../../stores/extensionsStore";
import { openTools } from "../../stores/toolsStore";
import { closeCommandBar } from "../../stores/commandBarStore";
import { WEB_APPS, supportsWebApps } from "../../services/web-apps";
import { toggleWebApp } from "../../services/web-app-panel";
import { readPanelAnchor } from "../../services/panel-presentation";
import { isTauriRuntime } from "../../services/bridge/runtime";

export function contextActions(tab?: TabItem) {
  const actions: (CommandItem & { keywords: string; group: string })[] = [];
  function add(group: "tabs" | "web" | "tools", id: string, title: string, keywords: string, run: () => unknown) {
    actions.push({ group, id: "cmd-"+id, title, keywords, icon:"zap", badge:tr(`commandbar.${group}`),
      subtitle:group === "tools" ? tr("commandbar.all") : tab?.title ?? "",
      action:async () => { await closeCommandBar(); await run(); } });
  }
  add("tabs","temporary",tr("commandbar.ephemeral"),"temporary ephemeral guia aba temporária",() => addEphemeralTab());
  add("tools","folders",tr("commandbar.folders"),"manage bookmark folders pastas favoritos",openBookmarkFolderManager);
  add("tools","folder",tr("commandbar.folder"),"new bookmark folder nova pasta favoritos",openCreateBookmarkFolder);
  add("tools","feeds","RSS","feeds notícias",() => openTools("feeds"));
  if (tab) {
    add("tabs","pin",tr(tab.is_pinned ? "commandbar.unpin" : "commandbar.pin"),
      tab.is_pinned ? "unpin tab desafixar aba" : "pin tab fixar aba",() => toggleTabPin(tab.id));
    if (/^https?:/i.test(tab.url)) {
      add("web","bookmark",tr("commandbar.bookmark"),"add bookmark favorite adicionar favorito",() => openBookmarkEditor(tab.title,tab.url));
      add("web","qr",tr("qr_code.title"),"qr code código",openQrCode);
      if (isTauriRuntime()) {
        add("web","reader",tr("commandbar.reader"),"reader reading leitura",() => openReaderMode(tab.id));
        add("web","mute",tr("commandbar.mute"),"mute unmute audio som",() => toggleTabMute(tab.id));
      }
    }
  }
  const anchor = (id: string) => document.querySelector<HTMLButtonElement>(`.titlebar-actions [data-action="${id}"]`);
  const privacy = anchor("privacy");
  if (privacy) add("tools","privacy",tr("privacy.controls"),"privacy privacidade",() => openPrivacy(privacy));
  if (anchor("resources")) add("tools","resources",tr("resources.title"),"cpu ram recursos resources",() => openResourcesPanel());
  if (anchor("video")) add("web","video",tr("video_download.title"),"download video baixar",() => openVideoDownload());
  if (anchor("extensions") || anchor("settings")) add("tools","extensions",tr("extensions.title"),"extensions extensões",() => openExtensionsPanel());
  if (supportsWebApps) for (const app of WEB_APPS) {
    const button = anchor(app.id) ?? anchor("settings");
    if (button) add("tools",app.id,tr(`${app.id}.open`),app.name,() => toggleWebApp(app.id,readPanelAnchor(button)));
  }
  return actions;
}
