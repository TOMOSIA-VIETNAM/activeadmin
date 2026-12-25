/**
 * Conditions a person adds on the filterable fields (`df.{n}.field`, `op`, `value`).
 * They combine with and. The server binds each value; this only writes the query.
 * Operators follow `op_fits` in `src/resource/list/filter.rs`.
 */
export type DynamicCondition = { field: string; op: string; value: string };

/** How many conditions one list keeps. The server refuses a higher index. */
export const MAX_CONDITIONS = 8;

const CONTAINS = ['text', 'textarea', 'code', 'markdown', 'email', 'gravatar'];
const RANGE = ['number', 'money', 'date', 'time', 'datetime'];
const EQUALS = ['select', 'status', 'country', 'boolean', 'belongs_to', 'tags', 'multi_select'];

/** Operators this kind of field accepts, in the order the form offers them. */
export function operators(kind: string): string[] {
  if (CONTAINS.includes(kind)) return ['contains', 'null', 'not_null'];
  if (RANGE.includes(kind)) return ['from', 'to', 'null', 'not_null'];
  if (EQUALS.includes(kind)) return ['is', 'null', 'not_null'];
  if (kind === 'stamp') return ['null', 'not_null'];
  return [];
}

export function needsValue(op: string): boolean {
  return op === 'contains' || op === 'is' || op === 'from' || op === 'to';
}

/** Conditions in the address, in index order. A gap ends the list. */
export function readConditions(params: URLSearchParams): DynamicCondition[] {
  const conditions: DynamicCondition[] = [];
  for (let index = 0; index < MAX_CONDITIONS; index++) {
    const field = params.get(`df.${index}.field`);
    const op = params.get(`df.${index}.op`);
    if (!field || !op) break;
    conditions.push({ field, op, value: params.get(`df.${index}.value`) ?? '' });
  }
  return conditions;
}

/**
 * Write conditions onto `params`. `valueOf` turns a date a person picked into
 * the instant the API compares, and returns nothing for an operator with no value.
 */
export function writeConditions(
  params: URLSearchParams,
  conditions: DynamicCondition[],
  valueOf: (condition: DynamicCondition) => string,
): void {
  conditions.slice(0, MAX_CONDITIONS).forEach((condition, index) => {
    params.set(`df.${index}.field`, condition.field);
    params.set(`df.${index}.op`, condition.op);
    const value = valueOf(condition);
    if (value) params.set(`df.${index}.value`, value);
  });
}

/** The value the API compares. A datetime bound is whatever `whenDatetime` returns. */
export function sentValue(
  condition: DynamicCondition,
  kind: string | undefined,
  whenDatetime: (value: string, end: 'from' | 'to') => string,
): string {
  if (!needsValue(condition.op) || !condition.value) return '';
  if (kind === 'datetime' && (condition.op === 'from' || condition.op === 'to')) {
    return whenDatetime(condition.value, condition.op);
  }
  return condition.value;
}

/** What a chip says after the field name. */
export function conditionPhrase(
  field: { kind: string; options: { value: string; label: string }[] },
  condition: DynamicCondition,
  say: (key: string) => string,
): string {
  const op = say(`list.op_${condition.op}`);
  if (!needsValue(condition.op) || !condition.value) return op;
  if (field.kind === 'boolean') {
    return `${op} ${say(condition.value === 'true' ? 'values.true_label' : 'values.false_label')}`;
  }
  const choice = field.options.find((option) => option.value === condition.value)?.label;
  return `${op} ${choice ?? condition.value}`;
}
