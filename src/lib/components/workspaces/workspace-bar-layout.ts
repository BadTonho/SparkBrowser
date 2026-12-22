export type HorizontalWorkspaceMode = "full" | "icons" | "collapsed";

export interface HorizontalWorkspaceLayoutInput {
  availableWidth: number;
  fullWidth: number;
  workspaceCount: number;
  iconPillWidth?: number;
  gap?: number;
  padding?: number;
}

/**
 * Picks how the horizontal toolbar workspace strip should render for the available width:
 * - "full": full icon + name pills when all of them fit without scrolling
 * - "icons": icon-only pills when full labels overflow but every icon still fits
 * - "collapsed": a single active-workspace icon button that opens a dropdown menu below it
 */
export function chooseHorizontalWorkspaceMode({
  availableWidth,
  fullWidth,
  workspaceCount,
  iconPillWidth = 30,
  gap = 2,
  padding = 4,
}: HorizontalWorkspaceLayoutInput): HorizontalWorkspaceMode {
  if (workspaceCount <= 0 || availableWidth <= 0) return "full";
  if (fullWidth <= availableWidth + 1) return "full";
  const iconsWidth =
    workspaceCount * iconPillWidth + Math.max(0, workspaceCount - 1) * gap + padding;
  if (iconsWidth <= availableWidth + 1) return "icons";
  return "collapsed";
}
