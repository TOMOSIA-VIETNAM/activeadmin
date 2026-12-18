import { createContext, useContext } from 'react';
import { displayKeys, type HotkeyConfig, type ShortcutAction } from '../lib/hotkeys';

export const HotkeySettings = createContext<HotkeyConfig | undefined>(undefined);

export default function KeyHint({ action, menu, className = '' }: { action?: ShortcutAction; menu?: string; className?: string }) {
  const config = useContext(HotkeySettings);
  const keys = action ? config?.bindings[action] : menu;
  if (config?.enabled === false || config?.badges === false || !keys) return null;
  return <kbd aria-hidden="true" className={`ml-1 whitespace-nowrap rounded border border-current/25 px-1 text-[0.7rem] ${className}`}>{displayKeys(keys)}</kbd>;
}
