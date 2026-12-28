import { panelPath } from '../lib/panelPath';
import { type IconName, iconKind, PATHS } from '../lib/icons';

/** A small line drawing, in the colour of the text beside it. */
export default function Icon({ name }: { name: IconName }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={`size-4 shrink-0 ${name === 'back' || name === 'sidebar' || name === 'logout' ? 'rtl:-scale-x-100' : ''}`}
    >
      <path d={PATHS[name]} />
    </svg>
  );
}

/** What a resource or page asked for with `.icon()`. */
export function MenuIcon({ icon }: { icon: string }) {
  const kind = iconKind(icon);
  if (kind === 'name') return <Icon name={icon as IconName} />;
  if (kind === 'heroicon') {
    return (
      <svg aria-hidden="true" viewBox="0 0 24 24" className="size-4 shrink-0">
        <use href={panelPath(`static/icons/heroicons.svg#${icon.slice('heroicon:'.length)}`)} />
      </svg>
    );
  }
  if (kind === 'text') return <>{icon}</>;
  // The file is a stencil, so it takes the text's colour and can't run anything.
  const mask = `url("${encodeURI(icon)}") center / contain no-repeat`;
  return <span className="size-4 shrink-0 bg-current" style={{ mask, WebkitMask: mask }} />;
}
