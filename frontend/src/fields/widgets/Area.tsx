import { lazy, Suspense, useMemo, useState } from 'react';
import { t } from '../../lib/i18n';
import type { InputProps, Take } from '../inputs/types';
import type { Show } from '../shown/types';
import { areaPolygons, drawnPolygon, type Position } from '../values/area';

const AreaMap = lazy(() => import('./AreaMap'));
const loading = () => <p role="status">{t('app.loading')}</p>;

function AreaInput({ field, controlId, value, onChange }: InputProps) {
  const polygons = useMemo(() => areaPolygons(value), [value]);
  const [drawing, setDrawing] = useState<Position[]>();
  const [preview, setPreview] = useState(false);
  const raw = typeof value === 'string' ? value : value ? JSON.stringify(value, null, 2) : '';

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap gap-2">
        {drawing ? (
          <>
            <button type="button" className="btn-primary" disabled={drawing.length < 3} onClick={() => {
              onChange(drawnPolygon(drawing));
              setDrawing(undefined);
              setPreview(true);
            }}>{t('area.apply')}</button>
            <button type="button" className="btn" disabled={drawing.length === 0} onClick={() => setDrawing(drawing.slice(0, -1))}>{t('area.undo')}</button>
            <button type="button" className="btn" onClick={() => setDrawing(undefined)}>{t('area.cancel')}</button>
          </>
        ) : (
          <button type="button" className="btn" onClick={() => setDrawing([])}>{t('area.draw')}</button>
        )}
        {!drawing && polygons.length > 0 && (
          <button type="button" className="btn" aria-expanded={preview} onClick={() => setPreview(!preview)}>{t('area.show')}</button>
        )}
        {!!raw && <button type="button" className="btn" onClick={() => {
          onChange(null);
          setDrawing(undefined);
          setPreview(false);
        }}>{t('area.clear')}</button>}
      </div>
      {(drawing || (preview && polygons.length > 0)) && (
        <>
          {drawing && <p className="text-sm text-slate-600">{t('area.instructions')}</p>}
          <Suspense fallback={loading()}>
            <AreaMap polygons={polygons} draft={drawing} tiles={field.area_tiles}
              onPoint={drawing ? (point) => setDrawing((points) => points && points.length < 1999 ? [...points, point] : points) : undefined}
            />
          </Suspense>
        </>
      )}
      <label className="block space-y-1 text-xs text-slate-600">
        <span>{t('area.geojson')}</span>
        <textarea id={controlId ?? field.key} name={field.key} className="input min-h-20 font-mono"
          value={raw} onChange={(event) => onChange(event.target.value)} />
      </label>
    </div>
  );
}

function AreaValue({ field, value, large, interactive }: Parameters<Show>[0]) {
  const polygons = useMemo(() => areaPolygons(value), [value]);
  const [open, setOpen] = useState(false);
  if (!polygons.length) return <span className="text-slate-400">—</span>;
  const vertices = polygons.flat().reduce((sum, ring) => sum + ring.length - 1, 0);
  return (
    <>
      <span>{t('area.count', { polygons: polygons.length, vertices })}</span>
      {large && interactive && (
        <details className="mt-2" onToggle={(event) => setOpen(event.currentTarget.open)}>
          <summary className="cursor-pointer font-medium text-brand-600">{t('area.show')}</summary>
          {open && (
            <Suspense fallback={loading()}>
              <AreaMap polygons={polygons} tiles={field.area_tiles} />
            </Suspense>
          )}
        </details>
      )}
    </>
  );
}

export const areaInput: Take = (props) => <AreaInput {...props} />;
export const areaValue: Show = (props) => <AreaValue {...props} />;
