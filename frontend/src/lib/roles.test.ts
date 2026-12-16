import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseMembers, setAction, setField } from './roles.ts';

test('allowing an action allows reading too', () => {
  const all = setAction({}, 'posts', 'update', true);
  assert.deepEqual(all.posts.actions.sort(), ['read', 'update']);
});

test('forbidding reading forbids everything, and the grant goes', () => {
  let all = setAction({}, 'posts', 'delete', true);
  all = setAction(all, 'posts', 'read', false);
  assert.deepEqual(all, {});
});

test('forbidding the last action leaves no grant', () => {
  let all = setAction({}, 'posts', 'read', true);
  all = setAction(all, 'posts', 'read', false);
  assert.deepEqual(all, {});
});

test('fields are hidden or made read-only only where there is a grant', () => {
  assert.deepEqual(setField({}, 'posts', 'hidden', 'cost', true), {});
  let all = setAction({}, 'posts', 'read', true);
  all = setField(all, 'posts', 'hidden', 'cost', true);
  all = setField(all, 'posts', 'readonly', 'price', true);
  assert.deepEqual(all.posts, { actions: ['read'], hidden: ['cost'], readonly: ['price'] });
  all = setField(all, 'posts', 'hidden', 'cost', false);
  assert.deepEqual(all.posts.hidden, []);
});

test('members are typed one per line, or with commas, once each', () => {
  assert.deepEqual(parseMembers(' ann\nbob, ann ,\n\ncy '), ['ann', 'bob', 'cy']);
});
