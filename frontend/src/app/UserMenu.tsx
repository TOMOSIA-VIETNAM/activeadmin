import { type ToggleEvent, useId, useRef } from 'react';
import type { MenuRef } from '../api/api';
import Icon, { MenuIcon } from '../components/Icon';
import Tip from '../components/Tip';
import { chooseLocale, locale, locales, t } from '../lib/i18n';
import { mayLeave } from './route';
import { ICON_TONE } from './menuTone';

type Props = {
  /** Who is signed in, if the app says. */
  user: string | null;
  narrow?: boolean;
  /** Links the app added above the language and sign-out. */
  links?: MenuRef[];
  onSignOut: () => void;
  /** Offered when the app has two-step sign-in and the user hasn't turned it on. */
  onTwoStep?: () => void;
};

const item =
  'flex min-h-8 pointer-coarse:min-h-10 w-full cursor-pointer items-center gap-2 rounded-md px-2.5 text-left text-sm text-slate-700 hover:bg-slate-100';

/** The signed-in user at the foot of the sidebar; language and sign-out drop from it. */
export default function UserMenu({ user, narrow, links = [], onSignOut, onTwoStep }: Props) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const name = user ?? t('app.account');

  // Above the button; beside it when the sidebar is only icons.
  const place = (event: ToggleEvent) => {
    const at = button.current?.getBoundingClientRect();
    const box = menu.current;
    if (event.newState !== 'open' || !at || !box) return;
    const beside = narrow && window.matchMedia('(min-width: 48rem)').matches;
    box.style.top = `${Math.max(8, (beside ? at.bottom : at.top - 4) - box.offsetHeight)}px`;
    box.style.left = `${beside ? at.right + 8 : at.left}px`;
  };

  return (
    <>
      <Tip text={narrow ? name : undefined} side="right" className="flex flex-col">
        <button
          ref={button}
          type="button"
          popoverTarget={id}
          className={`flex min-h-10 w-full cursor-pointer items-center gap-2 rounded-md px-1.5 text-left text-sm text-slate-700 hover:bg-slate-100 ${narrow ? 'md:justify-center md:px-0' : ''}`}
        >
          <span aria-hidden="true" className="grid size-7 shrink-0 place-items-center rounded-full bg-brand-100 text-xs font-semibold text-brand-700">
            {[...name][0]?.toUpperCase()}
          </span>
          <span className={`min-w-0 flex-1 truncate font-medium ${narrow ? 'md:sr-only' : ''}`}>{name}</span>
          <span className={`text-slate-400 ${narrow ? 'md:hidden' : ''}`}>
            <Icon name="chevrons" />
          </span>
        </button>
      </Tip>
      <div ref={menu} id={id} popover="auto" onToggle={place} className="popup fixed inset-auto m-0 w-56 rounded-lg p-1">
        <p className="truncate border-b border-slate-100 px-2.5 pb-1.5 pt-1 text-sm font-medium text-slate-900">{name}</p>
        {links.length > 0 && (
          <div className="border-b border-slate-100 py-1">
            {links.map((link) => (
              <a
                key={link.href}
                href={link.href}
                className={item}
                target={link.external ? '_blank' : undefined}
                rel={link.external ? 'noopener noreferrer' : undefined}
                aria-description={link.external ? t('values.opens_new_tab') : undefined}
                onClick={() => menu.current?.hidePopover()}
              >
                {link.icon && <span className={link.color ? ICON_TONE[link.color] : undefined}><MenuIcon icon={link.icon} /></span>}
                <span className="flex-1">{link.label}{link.external && <span aria-hidden="true"> ↗</span>}</span>
                {link.hotkey && <kbd className="text-[10px] text-slate-400">{link.hotkey}</kbd>}
              </a>
            ))}
          </div>
        )}
        {locales().length > 1 && (
          <div role="group" aria-label={t('app.language')} className="border-b border-slate-100 py-1">
            <p className="px-2.5 py-0.5 text-xs font-medium text-slate-500">{t('app.language')}</p>
            {locales().map((l) => (
              <button
                key={l.code}
                type="button"
                className={item}
                aria-pressed={l.code === locale()}
                onClick={() => l.code !== locale() && mayLeave() && chooseLocale(l.code)}
              >
                <span className="flex-1">{l.name}</span>
                {l.code === locale() && <Icon name="check" />}
              </button>
            ))}
          </div>
        )}
        <div className="pt-1">
          {onTwoStep && (
            <button
              type="button"
              className={item}
              onClick={() => {
                menu.current?.hidePopover();
                onTwoStep();
              }}
            >
              <Icon name="lock" />
              {t('mfa.menu')}
            </button>
          )}
          <button
            type="button"
            className={item}
            onClick={() => {
              menu.current?.hidePopover();
              onSignOut();
            }}
          >
            <Icon name="logout" />
            {t('actions.sign_out')}
          </button>
        </div>
      </div>
    </>
  );
}
