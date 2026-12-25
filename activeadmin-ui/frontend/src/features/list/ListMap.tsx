import { useEffect, useMemo, useRef } from 'react';
import { divIcon, featureGroup, map, marker, tileLayer, type FeatureGroup, type Map } from 'leaflet';
import 'leaflet/dist/leaflet.css';
import { type Resource, type Row, shortId } from '../../api/api';
import { go, href } from '../../app/route';
import { t } from '../../lib/i18n';
import { osmCopyright, osmTiles } from '../../lib/mapTiles';
import { segment } from '../../lib/ids.ts';

export default function ListMap({ resource, rows }: { resource: Resource; rows: Row[] }) {
  const element = useRef<HTMLDivElement>(null);
  const instance = useRef<Map>(null);
  const markers = useRef<FeatureGroup>(null);
  const points = useMemo(() => rows.flatMap((row) => row._map ? [{ id: row.id, target: row._record_resource, ...row._map }] : []), [rows]);

  useEffect(() => {
    const host = element.current!;
    const view = map(host, {
      zoomControl: false,
      attributionControl: false,
      scrollWheelZoom: false,
      maxBounds: [[-90, -180], [90, 180]],
    }).setView([0, 0], 2);
    tileLayer(osmTiles, { maxZoom: 19, noWrap: true }).addTo(view);
    instance.current = view;
    markers.current = featureGroup().addTo(view);
    const resize = new ResizeObserver(() => view.invalidateSize());
    resize.observe(host);
    return () => {
      resize.disconnect();
      view.remove();
    };
  }, []);

  useEffect(() => {
    const layer = markers.current!;
    layer.clearLayers();
    const icon = divIcon({ className: '', html: '<span class="block size-5 rounded-full border-2 border-white bg-brand-600 shadow"></span>',
      iconSize: [20, 20], iconAnchor: [10, 10] });
    for (const { id, target, point, label } of points) {
      const name = label || `#${shortId(id)}`;
      const pin = marker(point, { icon, title: name }).addTo(layer);
      const open = () => go(href(`${target ?? resource.name}/${segment(id)}`));
      const control = pin.getElement();
      control?.setAttribute('aria-label', t('list.map_open', { name }));
      control?.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          event.stopPropagation();
          open();
        }
      });
      pin.on('click', open);
    }
    if (points.length) {
      instance.current?.fitBounds(layer.getBounds(), { padding: [28, 28], maxZoom: 15 });
    } else {
      instance.current?.setView([0, 0], 2);
    }
  }, [points, resource.name]);

  return (
    <div className="space-y-1 border-b border-slate-200 p-3">
      <div className="relative isolate overflow-hidden rounded border border-slate-200">
        <div ref={element} className="h-72 w-full sm:h-96" role="region" aria-label={t('list.view_map')} />
        <div className="absolute start-2 top-2 z-[401] flex gap-1">
          <button type="button" className="btn bg-white" aria-label={t('area.zoom_in')} onClick={() => instance.current?.zoomIn()}>+</button>
          <button type="button" className="btn bg-white" aria-label={t('area.zoom_out')} onClick={() => instance.current?.zoomOut()}>−</button>
        </div>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500">
        <p role="status">{t(points.length ? 'list.map_count' : 'list.map_empty', { count: points.length })}</p>
        <a href={osmCopyright} className="hover:underline">© OpenStreetMap</a>
      </div>
    </div>
  );
}
