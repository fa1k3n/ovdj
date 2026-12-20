// Unit tests of the screen's RCP line parsing and framing: node dev/test.mjs
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { split, quote, Framer } = createRequire(import.meta.url)('../app.js');

// As rcp/src/line.rs splitting_quotes_and_escapes.
assert.deepEqual(split('PLAY 1-60  goals/x'), ['PLAY', '1-60', 'goals/x']);
assert.deepEqual(split('HELLO 0.1 "bench tablet"'), ['HELLO', '0.1', 'bench tablet']);
assert.deepEqual(split('X "a \\"b\\" \\\\ c\\nd"'), ['X', 'a "b" \\ c\nd']);
assert.deepEqual(split('X ""'), ['X', '']);
assert.equal(split('X "open'), null);
for (const p of ['goals/a', 'a b', 'say "hi"', 'back\\slash', '', 'two\nlines']) assert.deepEqual(split('X ' + quote(p)), ['X', p]);

const replies = [], events = [];
const f = new Framer(r => replies.push(r), (n, b) => events.push([n, b]));
// One message may hold several replies and events; a list ends with an empty line, even an empty list.
f.feed('RES w1 201 HELLO OK\r\n{"server":"RinkDJ 0.1"}\r\n101 PLAY\r\n{"layer":"1-60"}\r\nRES w2 200 CLS OK\r\ngoals/a 10000\r\ngoals/b 1\r\n\r\n');
f.feed('RES w3 200 QUEUE OK\r\n\r\nRES w4 202 PLAY OK\r\nRES w5 404 MATCH ERROR\r\nRES w6 400 ERROR\r\nFOO bar\r\n');
// A line split over two messages.
f.feed('101 MAT'); f.feed('CH\r\n{"id":"x","read":true}\r\n');
assert.deepEqual(replies.map(r => [r.req, r.code, r.ok]), [['w1', 201, true], ['w2', 200, true], ['w3', 200, true], ['w4', 202, true], ['w5', 404, false], ['w6', 400, false]]);
assert.equal(replies[0].line, '{"server":"RinkDJ 0.1"}');
assert.deepEqual(replies[1].list, ['goals/a 10000', 'goals/b 1']);
assert.deepEqual(replies[2].list, []);
assert.equal(replies[5].line, 'FOO bar');
assert.deepEqual(events, [['PLAY', { layer: '1-60' }], ['MATCH', { id: 'x', read: true }]]);
console.log('rcp-web: parser and framing ok');
