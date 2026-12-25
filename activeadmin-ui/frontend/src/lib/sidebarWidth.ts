import type { PanelLayout } from '../api/api.ts';

type Sidebar = PanelLayout['sidebar'];

/** The user's saved desktop preference, or the app's configured width. */
export function savedSidebarWidth(value: string | null, sidebar: Sidebar) {
  const width = Number(value);
  return sidebar.resizable && Number.isInteger(width) && width >= sidebar.min_width && width <= sidebar.max_width
    ? width
    : sidebar.width;
}

/** Leave at least 60% of desktop viewport space to the content. */
export function sidebarLimit(viewport: number, sidebar: Sidebar) {
  return Math.max(sidebar.min_width, Math.min(sidebar.max_width, Math.floor(viewport * 0.4)));
}
