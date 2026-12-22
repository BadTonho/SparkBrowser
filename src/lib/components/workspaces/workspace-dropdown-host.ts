import { mountPanelHost } from "../panels/panel-host";
import { workspaceDropdown, closeWorkspaceDropdown } from "../../stores/workspaceDropdownStore";
import { onTitlebarMenuPopoverAction, setTitlebarMenuPopover } from "../../services/bridge/titlebar-menu-popover";

export const mountWorkspaceDropdownHost = (root: HTMLElement, native: boolean) => mountPanelHost(root, native, {
  id: "titlebar-menu",
  sessionStore: workspaceDropdown,
  close: closeWorkspaceDropdown,
  set: setTitlebarMenuPopover,
  listen: onTitlebarMenuPopoverAction,
});
