export type Position = [number, number];
export type Polygon = Position[][];
export type Geometry = { type: 'Polygon'; coordinates: Polygon }
  | { type: 'MultiPolygon'; coordinates: Polygon[] };

function position(value: unknown): value is Position {
  return Array.isArray(value) && value.length === 2 &&
    typeof value[0] === 'number' && Math.abs(value[0]) <= 180 &&
    typeof value[1] === 'number' && Math.abs(value[1]) <= 90;
}

function polygon(value: unknown): value is Polygon {
  return Array.isArray(value) && value.length > 0 && value.every((ring) =>
    Array.isArray(ring) && ring.length >= 4 && ring.every(position) &&
    ring[0][0] === ring.at(-1)?.[0] && ring[0][1] === ring.at(-1)?.[1],
  );
}

export function areaPolygons(value: unknown): Polygon[] {
  let parsed = value;
  if (typeof value === 'string') {
    try {
      parsed = JSON.parse(value);
    } catch {
      return [];
    }
  }
  if (!parsed || typeof parsed !== 'object') return [];
  const { type, coordinates } = parsed as Partial<Geometry>;
  if (type === 'Polygon' && polygon(coordinates)) return [coordinates];
  if (type === 'MultiPolygon' && Array.isArray(coordinates) && coordinates.every(polygon)) return coordinates;
  return [];
}

export function areaWords(value: unknown): string {
  return areaPolygons(value).map((polygon) =>
    `(${polygon.map((ring) => `(${ring.map((point) => point.join(' ')).join(', ')})`).join(', ')})`,
  ).join(' / ');
}

export function drawnPolygon(points: Position[]): Geometry {
  return { type: 'Polygon', coordinates: [[...points, points[0]]] };
}
