import { useState } from 'react';
import { t } from '../../lib/i18n';
import type { Field } from '../../api/api';
import type { InputProps, Take } from '../inputs/types';
import type { Show } from '../shown/types';
import { coordinateParts, mapFrame, pointOf } from '../values/location';

function LocationInput({ field, controlId = field.key, value, onChange }: InputProps) {
  const parts = coordinateParts(value);
  return (
    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
      {(['latitude', 'longitude'] as const).map((axis, index) => (
        <label key={axis} className="space-y-1 text-xs text-slate-600">
          <span>{t(`location.${axis}`)}</span>
          <input
            id={index === 0 ? controlId : `${controlId}-longitude`}
            name={`${field.key}-${axis}`}
            type="text"
            inputMode="decimal"
            className="input"
            value={parts[index]}
            onChange={(event) => {
              const next = [...parts];
              next[index] = event.target.value.replaceAll(',', '.');
              onChange(next.some((part) => part.trim()) ? next.join(', ') : null);
            }}
          />
        </label>
      ))}
    </div>
  );
}

function LocationMap({ field, point }: { field: Field; point: [number, number] }) {
  const [open, setOpen] = useState(false);
  const [lat, lng] = point;
  const title = t('location.map_title');
  const staticMap = field.static_map_url
    ?.replaceAll('{lat}', String(lat))
    .replaceAll('{lng}', String(lng));

  return (
    <details className="mt-2" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary className="cursor-pointer font-medium text-brand-600">{t('location.show_map')}</summary>
      {open && (
        <div className="mt-2 space-y-1">
          {staticMap ? (
            <img src={staticMap} alt={title} className="max-w-full rounded-md border border-slate-200" referrerPolicy="no-referrer" />
          ) : (
            <iframe src={mapFrame(point)} title={title} className="h-64 w-full rounded-md border border-slate-200" referrerPolicy="no-referrer" />
          )}
          <a
            href={`https://www.openstreetmap.org/?mlat=${lat}&mlon=${lng}#map=15/${lat}/${lng}`}
            target="_blank" rel="noopener noreferrer" className="text-sm text-brand-600 hover:underline"
          >
            {t('location.open_map')}
          </a>
        </div>
      )}
    </details>
  );
}

export const locationInput: Take = (props) => <LocationInput {...props} />;

export const locationValue: Show = ({ field, value, large, interactive }) => {
  const point = pointOf(value);
  if (!point) return <span className="text-slate-400">—</span>;
  return (
    <>
      <span className="whitespace-nowrap tabular-nums">{point.join(', ')}</span>
      {large && interactive && <LocationMap field={field} point={point} />}
    </>
  );
};
