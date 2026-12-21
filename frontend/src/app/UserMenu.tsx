import { rtl } from '../lib/i18n';
import { type ToggleEvent, useId, useRef, useState } from 'react';
import type { MenuRef, Meta } from '../api/api';
import KeyHint from '../components/KeyHint';
import Icon, { MenuIcon } from '../components/Icon';
import { chooseLocale, locale, locales, t } from '../lib/i18n';
import { mayLeave } from './route';
import { ICON_TONE } from './menuTone';

type Props = {
  /** Who is signed in, if the app says. */
  user: string | null;
  avatar?: string | null;
  staffRole?: Meta['staff_role'];
  /** Links the app added above the language and sign-out. */
  links?: MenuRef[];
  onSignOut: () => void;
  /** Offered when the app has two-step sign-in and the user hasn't turned it on. */
  onTwoStep?: () => void;
};

const item =
  'flex min-h-8 pointer-coarse:min-h-10 w-full cursor-pointer items-center gap-2 rounded-md px-2.5 text-start text-sm text-slate-700 hover:bg-slate-100';

/** The signed-in user's account menu in the header. */
export default function UserMenu({ user, avatar, staffRole, links = [], onSignOut, onTwoStep }: Props) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const name = user ?? t('app.account');
  const [failedAvatar, setFailedAvatar] = useState<string>();

  // Align the popup to the button's end and keep it within the viewport.
  const place = (event: ToggleEvent) => {
    const at = button.current?.getBoundingClientRect();
    const box = menu.current;
    if (event.newState !== 'open' || !at || !box) return;
    const below = at.bottom + 4;
    const top = below + box.offsetHeight <= innerHeight - 8 ? below : at.top - box.offsetHeight - 4;
    box.style.top = `${Math.max(8, top)}px`;
    const edge = rtl() ? at.left : at.right - box.offsetWidth;
    box.style.left = `${Math.max(8, Math.min(edge, innerWidth - box.offsetWidth - 8))}px`;
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        popoverTarget={id}
        className="flex min-h-10 min-w-0 max-w-full cursor-pointer items-center gap-2 rounded-md px-2 text-start text-sm text-slate-700 hover:bg-slate-100 sm:max-w-xs"
      >
        {avatar && failedAvatar !== avatar ? (
          <img src={avatar} width={32} height={32} alt="" referrerPolicy="no-referrer"
            className="size-8 shrink-0 rounded-full object-cover" onError={() => setFailedAvatar(avatar)} />
        ) : (
          <span aria-hidden="true" className="grid size-8 shrink-0 place-items-center rounded-full bg-brand-100 text-xs font-semibold text-brand-700">
            {[...name][0]?.toUpperCase()}
          </span>
        )}
        <span className="min-w-0 truncate font-medium">{name}</span>
        <span className="shrink-0 text-slate-400"><Icon name="chevrons" /></span>
      </button>
      <div ref={menu} id={id} popover="auto" onToggle={place}
        className="popup fixed inset-auto m-0 max-h-[calc(100dvh-1rem)] w-56 overflow-y-auto rounded-lg p-1">
        <div className="border-b border-slate-100 px-2.5 pb-1.5 pt-1 text-sm">
          <p className="break-words font-medium text-slate-900">{name}</p>
          {staffRole && <p className="text-xs text-slate-500">{t(`app.staff_${staffRole}`)}</p>}
        </div>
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
                <KeyHint menu={link.hotkey} className="text-slate-500" />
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
