export type ShortcutAction = 'help' | 'search' | 'global_search' | 'create' | 'edit' | 'save' | 'save_alternate' | 'theme' | 'next_record' | 'previous_record';
export type HotkeyConfig = {
  enabled: boolean;
  badges: boolean;
  bindings: Partial<Record<ShortcutAction, string | null>>;
};

export function keyChord(event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey' | 'isComposing' | 'repeat' | 'defaultPrevented'>) {
  if (event.defaultPrevented || event.isComposing || event.repeat) return;
  const mod = event.ctrlKey || event.metaKey;
  if ((event.ctrlKey && event.metaKey) || (mod && (event.altKey || event.shiftKey)) || (event.altKey && event.shiftKey)) return;
  if (event.key === '?' && !mod && !event.altKey) return '?';
  const key = event.key === 'Enter' ? 'Enter' : event.key.toLowerCase();
  const prefix = mod ? 'Mod+' : event.altKey ? 'Alt+' : event.shiftKey ? 'Shift+' : '';
  return /^[a-z0-9/]$/.test(key) || (key === 'Enter' && prefix) ? prefix + key : undefined;
}

export const typingIn = (target: EventTarget | null) =>
  target instanceof HTMLElement && (target.isContentEditable || !!target.closest('input,textarea,select,[role="textbox"]'));

export const shortcutModal = () => [...document.querySelectorAll('dialog[open], [data-shortcut-modal]')].at(-1);

export function displayKeys(keys: string, mac = navigator.platform.startsWith('Mac')) {
  return keys.split(' ').map(key => key.split('+').map(part => {
    if (part === 'Mod') return mac ? '⌘' : 'Ctrl';
    return part.length === 1 ? part.toUpperCase() : part;
  }).join('+')).join(' ');
}
