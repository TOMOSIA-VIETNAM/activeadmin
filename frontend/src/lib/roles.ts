// The permission matrix of a role, as it is edited: resource by resource.

export const ACTIONS = ['read', 'create', 'update', 'delete'] as const;
export type RoleAction = (typeof ACTIONS)[number];

export type Grant = { actions: string[]; hidden: string[]; readonly: string[] };
export type Permissions = Record<string, Grant>;

const EMPTY: Grant = { actions: [], hidden: [], readonly: [] };

const without = <T,>(list: T[], item: T) => list.filter((x) => x !== item);
const with_ = <T,>(list: T[], item: T) => (list.includes(item) ? list : [...list, item]);

/**
 * Allow or forbid `action` on `resource`. Doing anything needs reading, so
 * allowing one allows that too, and forbidding reading forbids everything.
 */
export function setAction(all: Permissions, resource: string, action: RoleAction, on: boolean): Permissions {
  const now = all[resource] ?? EMPTY;
  let actions = on ? with_(now.actions, action) : without(now.actions, action);
  if (on) actions = with_(actions, 'read');
  if (!on && action === 'read') actions = [];
  const next = { ...all };
  if (actions.length === 0) delete next[resource];
  else next[resource] = { ...now, actions };
  return next;
}

/** Hide a field, or make it read-only, for those with this role. */
export function setField(all: Permissions, resource: string, kind: 'hidden' | 'readonly', field: string, on: boolean): Permissions {
  const now = all[resource];
  if (!now) return all;
  const list = on ? with_(now[kind], field) : without(now[kind], field);
  return { ...all, [resource]: { ...now, [kind]: list } };
}

/** The pids typed one per line, or separated by commas. */
export const parseMembers = (text: string): string[] => [
  ...new Set(
    text
      .split(/[\n,]/)
      .map((m) => m.trim())
      .filter(Boolean),
  ),
];
