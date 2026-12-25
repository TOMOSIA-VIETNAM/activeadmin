import { arrayValue } from '../widgets/Array';
import { areaValue } from '../widgets/Area';
import { locationValue } from '../widgets/Location';
import { enabledKeys } from '../values/booleanGroup';
import { externalImageValue } from '../widgets/ExternalImage';
import { starsValue } from '../widgets/Stars';
import type { Kind } from '../../api/api';
import { aggregate, money, number, range } from './numbers';
import { boolean, multiSelect, select, stamp, status, tags } from './choices';
import { date, datetime, time } from './times';
import { belongsTo, belongsToAny, email, manyToMany, recordLink, text } from './links';
import { file, files } from './files';
import { code, color, json, markdown, richText, textarea } from './writing';
import { keyValue, repeater } from './structured';
import type { Show } from './types';

export { moment } from './times';
export { textOf } from './writing';
export type { Shown } from './types';

/**
 * How each kind draws a stored value. A `Record` over every kind, so a new
 * kind doesn't compile until it is listed here; `undefined` leaves a kind to
 * its plain text.
 */
export const shows: Record<Kind, Show | undefined> = {
  text,
  textarea,
  email,
  number,
  money,
  boolean,
  select,
  multi_select: multiSelect,
  boolean_group: (shown) => multiSelect({ ...shown, value: enabledKeys(shown.field, shown.value) }),
  checkbox_list: multiSelect,
  datetime,
  stamp,
  color,
  belongs_to: belongsTo,
  belongs_to_any: belongsToAny,
  computed: undefined,
  preview: undefined,
  block: undefined,
  heading: undefined,
  hidden: undefined,
  record_link: recordLink,
  location: locationValue,
  area: areaValue,
  array: arrayValue,
  date,
  time,
  tags,
  password: undefined,
  json,
  many_to_many: manyToMany,
  file,
  files,
  rich_text: richText,
  code,
  markdown,
  key_value: keyValue,
  repeater,
  blocks: repeater,
  aggregate,
  status,
  range,
  stars: starsValue,
  external_image: externalImageValue,
  gravatar: externalImageValue,
  country: ({ field, value }) => {
    const code = String(value).toUpperCase();
    return field.country?.display_code ? code : field.options.find((option) => option.value === code)?.label ?? code;
  },
};
