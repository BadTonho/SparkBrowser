import { mountPanelHost } from "../panels/panel-host";
import { titlebarMenu, closeTitlebarMenu } from "../../stores/titlebarMenuStore";
import { onTitlebarMenuPopoverAction, setTitlebarMenuPopover } from "../../services/bridge/titlebar-menu-popover";

export const mountTitlebarMenuHost = (root: HTMLElement, native: boolean) => mountPanelHost(root, native, {
  id: "titlebar-menu",
  sessionStore: titlebarMenu,
  close: closeTitlebarMenu,
  set: setTitlebarMenuPopover,
  listen: onTitlebarMenuPopoverAction,
});
