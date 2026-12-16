import { deepStrictEqual, equal } from 'node:assert/strict';
import { test } from 'node:test';
import { areaPolygons, areaWords, drawnPolygon } from './area.ts';

test('closes a drawn ring and presents positions in longitude-latitude order', () => {
  const polygon = drawnPolygon([[10, 50], [11, 50], [10, 51]]);
  deepStrictEqual(areaPolygons(polygon), [[[[10, 50], [11, 50], [10, 51], [10, 50]]]]);
  equal(areaWords(JSON.stringify(polygon)), '((10 50, 11 50, 10 51, 10 50))');
});

test('does not render open rings or positions outside geographic bounds', () => {
  deepStrictEqual(areaPolygons({ type: 'Polygon', coordinates: [[[0, 0], [1, 0], [1, 1], [0, 1]]] }), []);
  deepStrictEqual(areaPolygons(drawnPolygon([[181, 0], [179, 0], [179, 1]])), []);
});
