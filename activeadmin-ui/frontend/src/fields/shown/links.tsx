import type { Id, Row } from '../../api/api';
import { shortId } from '../../api/api';
import { t } from '../../lib/i18n';
import { href } from '../../app/route';
import { selectedReference } from '../values/reference';
import type { Show } from './types';
import { segment } from '../../lib/ids.ts';

const link = 'text-brand-600 hover:underline';

const associationHref = (field: string, row: Row, target: string, id: unknown) =>
  href(`${row._association_resources?.[field]?.[String(id)] ?? target}/${segment(String(id))}`);

export const belongsTo: Show = ({ field, row, value, interactive }) => {
  // No target: the user may not see what this points to.
  if (!field.target) return <>#{String(value)}</>;
  const name = row._labels?.[field.key] ?? `#${value}`;
  if (!interactive) return <>{name}</>;
  return <a href={associationHref(field.key, row, field.target.resource, value)} className={link}>{name}</a>;
};

export const belongsToAny: Show = ({ field, row, value, interactive }) => {
  const item = selectedReference(value);
  if (!item || item.id === '') return null;
  const name = row._labels?.[field.key] ?? `#${item.id}`;
  const target = field.reference?.targets.find((target) => target.resource === item.type);
  if (!interactive || !target) return <>{name}</>;
  return <a href={href(`${target.resource}/${segment(String(item.id))}`)} className={link}>{name}</a>;
};

export const recordLink: Show = ({ field, row, value, interactive }) => {
  const name = row._labels?.[field.key] ?? `#${value}`;
  if (!interactive || !field.target) return <>{name}</>;
  return (
    <a
      href={associationHref(field.key, row, field.target.resource, value)}
      className={link}
      target={field.open_in_new_tab ? '_blank' : undefined}
      rel={field.open_in_new_tab ? 'noopener noreferrer' : undefined}
      aria-description={field.open_in_new_tab ? t('values.opens_new_tab') : undefined}
    >
      {name}
    </a>
  );
};

export const manyToMany: Show = ({ field, row, value, interactive }) => {
  const names = row._labels?.[field.key];
  return (
    <span className="flex flex-wrap gap-1">
      {(value as Id[]).map((id, i) => {
        const chip = 'rounded-full bg-slate-100 px-2 py-0.5 text-xs';
        const name = Array.isArray(names) ? names[i] : `#${shortId(id)}`;
        return field.target && interactive ? (
          <a key={id} href={associationHref(field.key, row, field.target.resource, id)} className={`${chip} ${link}`}>
            {name}
          </a>
        ) : (
          <span key={id} className={chip}>{name}</span>
        );
      })}
    </span>
  );
};

export const email: Show = ({ value, interactive }) =>
  interactive ? <a href={`mailto:${value}`} className={link}>{String(value)}</a> : <>{String(value)}</>;

export const text: Show = ({ field, value, interactive }) =>
  field.as_html ? <span dangerouslySetInnerHTML={{ __html: String(value) }} /> :
  field.protocol && interactive ? <a href={`${field.protocol}:${value}`} className={link}>{String(value)}</a> : <>{String(value)}</>;
