import { calendarDate } from '../widgets/DatePicker';
import { arrayInput } from '../widgets/Array';
import { areaInput } from '../widgets/Area';
import { locationInput } from '../widgets/Location';
import { externalImageInput } from '../widgets/ExternalImage';
import { starsInput } from '../widgets/Stars';
import type { Kind } from '../../api/api';
import { boolean, booleanGroup, checkboxList, country, multiSelect, select, stamp, tags } from './choices';
import { file, files } from './files';
import { belongsTo, belongsToAny, manyToMany } from './records';
import { keyValue, repeater } from './structured';
import { code, color, datetime, json, markdown, money, number, password, range, richText, text, textarea, time, typed } from './text';
import type { Take } from './types';

export type { InputProps } from './types';

/**
 * The input of each kind. A `Record` over every kind, so a new kind doesn't
 * compile until it is listed here; `text` is what a kind with nothing of its
 * own gets.
 */
export const takes: Record<Kind, Take> = {
  text,
  textarea,
  email: typed,
  number,
  money,
  boolean,
  select,
  // Its values are chosen from a list, as a select's are.
  status: select,
  multi_select: multiSelect,
  datetime,
  stamp,
  color,
  belongs_to: belongsTo,
  belongs_to_any: belongsToAny,
  computed: text,
  preview: () => null,
  // The list it's in draws it.
  block: () => null,
  heading: () => null,
  hidden: () => null,
  record_link: () => null,
  location: locationInput,
  area: areaInput,
  array: arrayInput,
  date: calendarDate,
  time,
  tags,
  password,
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
  aggregate: text,
  range,
  stars: starsInput,
  external_image: externalImageInput,
  gravatar: externalImageInput,
  country,
  boolean_group: booleanGroup,
  checkbox_list: checkboxList,
};
