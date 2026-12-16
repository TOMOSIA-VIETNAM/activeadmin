import { useEffect, useRef } from 'react';
import { circleMarker, featureGroup, map, polygon, polyline, tileLayer, type FeatureGroup, type Map } from 'leaflet';
import 'leaflet/dist/leaflet.css';
import type { Field } from '../../api/api';
import { t } from '../../lib/i18n';
import type { Polygon, Position } from '../values/area';

const tiles = 'https://tile.openstreetmap.org/{z}/{x}/{y}.png';
const color = '#2563eb';
const mapPoint = ([lng, lat]: Position): [number, number] => [lat, lng];
const decimal = (value: number) => Math.round(value * 1e6) / 1e6;

type Props = {
  polygons: Polygon[];
  draft?: Position[];
  onPoint?: (point: Position) => void;
  tiles?: Field['area_tiles'];
};

export default function AreaMap({ polygons, draft, onPoint, tiles: provider }: Props) {
  const element = useRef<HTMLDivElement>(null);
  const instance = useRef<Map>(null);
  const shapes = useRef<FeatureGroup>(null);
  const drawing = useRef<FeatureGroup>(null);
  const latest = useRef(onPoint);
  latest.current = onPoint;

  useEffect(() => {
    const host = element.current!;
    const view = map(host, {
      zoomControl: false,
      attributionControl: false,
      scrollWheelZoom: false,
      doubleClickZoom: false,
      maxBounds: [[-90, -180], [90, 180]],
    }).setView([0, 0], 2);
    tileLayer(provider?.url ?? tiles, { maxZoom: 19, noWrap: true }).addTo(view);
    instance.current = view;
    shapes.current = featureGroup().addTo(view);
    drawing.current = featureGroup().addTo(view);
    view.on('click', ({ latlng }) => {
      const point = latlng.wrap();
      latest.current?.([decimal(point.lng), decimal(point.lat)]);
    });
    const resize = new ResizeObserver(() => view.invalidateSize());
    resize.observe(host);
    return () => {
      resize.disconnect();
      view.remove();
    };
  }, [provider]);

  useEffect(() => {
    const layers = shapes.current!;
    layers.clearLayers();
    for (const rings of polygons) {
      polygon(rings.map((ring) => ring.map(mapPoint)), { color, weight: 2, interactive: false }).addTo(layers);
    }
    if (polygons.length) instance.current?.fitBounds(layers.getBounds(), { padding: [24, 24], maxZoom: 16 });
  }, [polygons, provider]);

  useEffect(() => {
    const layer = drawing.current!;
    layer.clearLayers();
    if (draft?.length) {
      circleMarker(mapPoint(draft[0]), { color, radius: 4, interactive: false }).addTo(layer);
      polyline(draft.map(mapPoint), { color, weight: 3, dashArray: '4 4', interactive: false }).addTo(layer);
    }
  }, [draft, provider]);

  return (
    <div className="space-y-1">
      <div className="relative isolate overflow-hidden rounded border border-slate-200">
        <div ref={element} role="region" aria-label={t('area.map')} className={`h-64 w-full ${onPoint ? 'cursor-crosshair' : ''}`} />
        <div className="absolute left-2 top-2 z-[401] flex gap-1">
          <button type="button" className="btn bg-white" aria-label={t('area.zoom_in')} onClick={() => instance.current?.zoomIn()}>+</button>
          <button type="button" className="btn bg-white" aria-label={t('area.zoom_out')} onClick={() => instance.current?.zoomOut()}>−</button>
        </div>
      </div>
      <p className="text-xs text-slate-500">
        {provider?.attribution ?? <a href="https://www.openstreetmap.org/copyright" className="hover:underline">© OpenStreetMap</a>}
      </p>
    </div>
  );
}
