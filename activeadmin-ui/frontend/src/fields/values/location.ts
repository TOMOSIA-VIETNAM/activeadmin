export function coordinateParts(value: unknown): [string, string] {
  const parts = Array.isArray(value) ? value : typeof value === 'string' ? value.split(',') : [];
  return [String(parts[0] ?? '').trim(), String(parts[1] ?? '').trim()];
}

export function pointOf(value: unknown): [number, number] | undefined {
  if (typeof value !== 'string' || value.split(',').length !== 2) return undefined;
  const [lat, lng] = coordinateParts(value);
  if (!lat || !lng) return undefined;
  const latitude = Number(lat);
  const longitude = Number(lng);
  if (!Number.isFinite(latitude) || !Number.isFinite(longitude) ||
      Math.abs(latitude) > 90 || Math.abs(longitude) > 180) return undefined;
  return [latitude, longitude];
}

export function mapFrame([lat, lng]: [number, number]): string {
  const bbox = [
    Math.max(-180, lng - 0.015), Math.max(-90, lat - 0.01),
    Math.min(180, lng + 0.015), Math.min(90, lat + 0.01),
  ];
  const query = new URLSearchParams({ bbox: bbox.join(','), layer: 'mapnik', marker: `${lat},${lng}` });
  return `https://www.openstreetmap.org/export/embed.html?${query}`;
}
