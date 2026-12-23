import assert from 'node:assert/strict';
import { test } from 'node:test';

import { identityOf, movedUnder, sameSubject } from './identity.ts';

const encoded = (claims: object) => Buffer.from(JSON.stringify(claims)).toString('base64url');
const jwt = (claims: object) => `header.${encoded(claims)}.signature`;
const impersonation = `impersonate.${encoded({ admin: 'a', target: 'b' })}.tag`;

test('a new token of the same user is the same identity', () => {
  const pinned = identityOf(jwt({ pid: 'a', exp: 1 }));
  const renewed = jwt({ pid: 'a', exp: 2 });
  assert.equal(movedUnder(pinned, renewed, false), false);
  assert.equal(sameSubject(pinned, renewed), true);
  assert.equal(sameSubject(pinned, jwt({ pid: 'b' })), false);
});

test('another user or an impersonation moves the tab', () => {
  const pinned = identityOf(jwt({ pid: 'a' }));
  assert.equal(movedUnder(pinned, jwt({ pid: 'b' }), false), true);
  assert.equal(movedUnder(pinned, impersonation, false), true);
  assert.equal(movedUnder(identityOf(impersonation), jwt({ pid: 'a' }), false), true);
});

test('signing out elsewhere matters only where a cookie could still sign in', () => {
  const pinned = identityOf(impersonation);
  assert.equal(movedUnder(pinned, null, false), false);
  assert.equal(movedUnder(pinned, null, true), true);
  assert.equal(movedUnder(undefined, 'anything', true), false);
});

test('a token that says nothing cannot be compared', () => {
  assert.equal(sameSubject(identityOf('opaque'), 'other'), undefined);
  assert.equal(movedUnder(identityOf('opaque'), 'other', false), true);
});
