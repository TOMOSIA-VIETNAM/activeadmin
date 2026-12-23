import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Field, Id, List, Row } from '../api/api';

/** What an app registers with `activeadmin.field(name, ...)`. */
export type Component = {
  show?: (el: HTMLElement, value: unknown, info: { field: Field; record: Row }) => void;
  edit?: (el: HTMLElement, value: unknown, onChange: (value: unknown) => void, info: { field: Field; id: string }) => void;
};

/** What an app registers with `activeadmin.page(key, ...)`. */
export type PageComponent = {
  /** May return a function to call when the page is left or drawn again. */
  render: (
    el: HTMLElement,
    data: unknown,
    info: { reload: (params?: Record<string, string>) => void },
  ) => void | (() => void);
};

/** What an app registers with `activeadmin.view(key, ...)`. */
export type ListViewComponent = {
  render: (el: HTMLElement, rows: Row[], info: Pick<List, 'page' | 'total' | 'total_pages' | 'more'> & {
    resource: string;
    locale: string;
    href: (id: Id) => string;
  }) => void | (() => void);
};

/** What an app registers with `activeadmin.card(key, ...)`. */
export type CardComponent = {
  render: (el: HTMLElement, value: unknown, info: { label: string; locale: string; range?: string }) => void | (() => void);
};

declare global {
  interface Window {
    activeadmin?: {
      request?: (path: string, options?: { method?: string; body?: unknown }) => Promise<unknown>;
      fields: Record<string, Component>;
      pages: Record<string, PageComponent>;
      slots?: Record<string, { render: (el: HTMLElement, subject: unknown, info: { resource: string; place: string }) => void | (() => void) }>;
      views?: Record<string, ListViewComponent>;
      cards?: Record<string, CardComponent>;
    };
  }
}

export const componentFor = (field: Field): Component | undefined =>
  field.component ? window.activeadmin?.fields[field.component] : undefined;

type Props = {
  /** Fill the element. Runs again only when `redraw` changes. */
  draw: (el: HTMLElement) => void;
  redraw: unknown;
  /** Shown instead if `draw` throws. */
  fallback: ReactNode;
};

/** An element the app's own code draws into. */
export default function Custom({ draw, redraw, fallback }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    try {
      draw(el);
    } catch (error) {
      console.error(error);
      setFailed(true);
    }
    return () => el.replaceChildren();
  }, [redraw]);

  return failed ? <>{fallback}</> : <div ref={ref} />;
}
