import type { Id } from '../api';
import { shortId } from '../api';
import { href } from '../route';
import type { Show } from './types';

const link = 'text-brand-600 hover:underline';

export const belongsTo: Show = ({ field, row, value }) => {
  // No target: the user may not see what this points to.
  if (!field.target) return <>#{String(value)}</>;
  return (
    <a href={href(`${field.target.resource}/${value}`)} className={link}>
      {row._labels?.[field.key] ?? `#${value}`}
    </a>
  );
};

export const manyToMany: Show = ({ field, row, value }) => {
  const names = row._labels?.[field.key];
  return (
    <span className="flex flex-wrap gap-1">
      {(value as Id[]).map((id, i) => {
        const chip = 'rounded-full bg-slate-100 px-2 py-0.5 text-xs';
        const name = Array.isArray(names) ? names[i] : `#${shortId(id)}`;
        return field.target ? (
          <a key={id} href={href(`${field.target.resource}/${id}`)} className={`${chip} ${link}`}>
            {name}
          </a>
        ) : (
          <span key={id} className={chip}>{name}</span>
        );
      })}
    </span>
  );
};

export const email: Show = ({ value }) => (
  <a href={`mailto:${value}`} className={link}>{String(value)}</a>
);

export const text: Show = ({ field, value }) =>
  field.protocol ? <a href={`${field.protocol}:${value}`} className={link}>{String(value)}</a> : <>{String(value)}</>;
