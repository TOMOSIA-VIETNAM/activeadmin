import { useContext, useEffect, useState } from 'react';
import Dialog from '../components/Dialog';
import Tip from '../components/Tip';
import { HotkeySettings } from '../components/KeyHint';
import { chooseScheme } from '../lib/appearance';
import { displayKeys, keyChord, shortcutModal, typingIn, type ShortcutAction } from '../lib/hotkeys';
import { t } from '../lib/i18n';

type Binding = { keys: string; label: string };

function target(action: ShortcutAction, modal = shortcutModal()): HTMLElement | undefined {
  if (modal && (action === 'save' || action === 'save_alternate')) {
    return [...modal.querySelectorAll<HTMLElement>('[data-hotkey="save"]')].find(usable);
  }
  if (modal && !(action === 'global_search' && modal.hasAttribute('data-shortcut-modal'))) return;
  const control = action === 'save_alternate' ? 'save' : action;
  const matches = (key: string) => [...document.querySelectorAll<HTMLElement>(`[data-hotkey="${key}"]`)].find(usable);
  return matches(control) ?? (action === 'search' ? matches('global_search') : undefined);
}

function usable(element: HTMLElement) {
  return !element.closest('[inert]') && !element.matches(':disabled') && element.getClientRects().length > 0;
}

export default function HotkeyPanel({ menu }: { menu: Binding[] }) {
  const config = useContext(HotkeySettings);
  const [help, setHelp] = useState<Binding[]>();

  function showHelp() {
    const available: Binding[] = [];
    for (const [action, keys] of Object.entries(config?.bindings ?? {})) {
      if (keys && target(action as ShortcutAction)) available.push({ keys, label: t(`hotkeys.${action}`) });
    }
    setHelp([...available, ...menu]);
  }

  useEffect(() => {
    if (!config?.enabled) return;
    function onKey(event: KeyboardEvent) {
      const chord = keyChord(event);
      if (!chord || (typingIn(event.target) && !/^(Mod|Alt)\+/.test(chord))) return;
      const action = (Object.keys(config!.bindings) as ShortcutAction[]).find(key => config!.bindings[key] === chord);
      if (!action) return;
      if (action === 'help' && help) {
        event.preventDefault();
        setHelp(undefined);
        return;
      }
      const control = target(action);
      if (!control) return;
      event.preventDefault();
      if (action === 'theme') {
        const current = document.documentElement.dataset.theme;
        chooseScheme(current === 'light' ? 'dark' : current === 'dark' ? 'auto' : 'light');
      } else if (action === 'search' && control instanceof HTMLInputElement) {
        control.focus();
      } else control.click();
    }
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [config, help]);

  if (!config?.enabled) return null;
  const helpKeys = config.bindings.help;
  return (
    <>
      <Tip text={helpKeys ? `${t('hotkeys.help')} (${displayKeys(helpKeys)})` : t('hotkeys.help')} className="inline-flex max-md:hidden">
        <button type="button" data-hotkey="help" className="btn-icon" aria-label={t('hotkeys.help')} onClick={showHelp}>
          <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className="size-4">
            <path d="M3 6h18v12H3ZM7 10h.01M11 10h.01M15 10h.01M7 14h10" />
          </svg>
        </button>
      </Tip>
      {help && (
        <Dialog title={t('hotkeys.help')} onCancel={() => setHelp(undefined)}>
          <dl className="space-y-2">
            {help.map(({ keys, label }) => (
              <div key={keys} className="flex items-baseline justify-between gap-4">
                <dt>{label}</dt>
                <dd><kbd className="rounded border border-slate-300 px-1.5 py-0.5">{displayKeys(keys)}</kbd></dd>
              </div>
            ))}
          </dl>
        </Dialog>
      )}
    </>
  );
}
