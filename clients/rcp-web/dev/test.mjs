// Unit tests of the screen's RCP line parsing and framing: node dev/test.mjs
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { split, quote, Framer, anyDucked, announceCommands, stopCommands, padCommand, newGameCommand, resendsItself, stopNowCommands, stoppableLanes, stopOrder, addToLane, removeFromLane } = createRequire(import.meta.url)('../app.js');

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
f.feed('RES w3 200 CLS OK\r\n\r\nRES w4 202 PLAY OK\r\nRES w5 404 MATCH ERROR\r\nRES w6 400 ERROR\r\nFOO bar\r\n');
// A line split over two messages.
f.feed('101 MAT'); f.feed('CH\r\n{"id":"x","read":true}\r\n');
assert.deepEqual(replies.map(r => [r.req, r.code, r.ok]), [['w1', 201, true], ['w2', 200, true], ['w3', 200, true], ['w4', 202, true], ['w5', 404, false], ['w6', 400, false]]);
assert.equal(replies[0].line, '{"server":"RinkDJ 0.1"}');
assert.deepEqual(replies[1].list, ['goals/a 10000', 'goals/b 1']);
assert.deepEqual(replies[2].list, []);
assert.equal(replies[5].line, 'FOO bar');
assert.deepEqual(events, [['PLAY', { layer: '1-60' }], ['MATCH', { id: 'x', read: true }]]);
// Stop and Announce act on every channel, so a song on the Crowd SFX lane (channel 2) is stopped and ducked too.
// STOP takes one lane: Stop music stops each sounding or covered lane, the lowest layer first, so a covered lane
// (the break music under a goal song) is gone before the goal song stops and never comes back in between.
const chans = { 1: { duck: 1 }, 2: { duck: 1 } };
assert.deepEqual(stopCommands(chans), [], 'nothing sounds: nothing to stop');
const fg = { clip: 'x', position: 0, paused: false };
const playing = { 1: { duck: 1, layers: {
  10: { foreground: null, suspended: null, background: { clip: 'i' } },
  20: { foreground: null, suspended: fg },
  60: { foreground: fg, suspended: null },
  100: { foreground: { ...fg, paused: true }, suspended: null } } },
  2: { duck: 1, layers: { 10: { foreground: fg, suspended: null } } } };
assert.deepEqual(stoppableLanes(playing), ['1-20', '1-60', '1-100', '2-10'], 'numeric order, covered and paused lanes too, not a cued one');
assert.deepEqual(stopCommands(playing), ['STOP 1-20 MIX 800', 'STOP 1-60 MIX 800', 'STOP 1-100 MIX 800', 'STOP 2-10 MIX 800']);
// A tap on a playing pad stops the same way as Stop music.
assert.equal(padCommand('playing', '1-60'), stopCommands(playing)[1]);
// Pressed again, undelivered ones go first in the same order, once per lane.
assert.deepEqual(stopOrder(['STOP 1-60 MIX 800', 'STOP 1-20 MIX 800', 'STOP 1-60 MIX 800']), ['STOP 1-20 MIX 800', 'STOP 1-60 MIX 800']);
assert.equal(anyDucked(chans), false);
assert.deepEqual(announceCommands(chans, 20), ['MIXER 1 DUCK 0.20 300', 'MIXER 2 DUCK 0.20 300']);
assert.equal(anyDucked({ 1: { duck: 1 }, 2: { duck: 0.2 } }), true, 'one ducked channel counts');
assert.deepEqual(announceCommands({ 1: { duck: 1 }, 2: { duck: 0.2 } }, 20), ['MIXER 1 DUCK 1.0 800', 'MIXER 2 DUCK 1.0 800']);
// A tap on a playing pad stops it; on a covered, paused, cued or empty pad it plays.
assert.equal(padCommand('playing', '2-10'), 'STOP 2-10 MIX 800');
for (const st of ['suspended', 'cued', 'empty']) assert.equal(padCommand(st, '1-60'), 'PLAY 1-60');

// New game: the session loaded, fresh; else a new one.
assert.equal(newGameCommand({ name: 'Final 3', modified: true }), 'SESSION LOAD "Final 3" FRESH');
assert.equal(newGameCommand({ name: null, modified: false }), 'SESSION NEW');
assert.equal(newGameCommand(null), 'SESSION NEW');
// Only read marks go again by themselves after a reconnect; music commands wait for the operator.
assert.ok(resendsItself('MATCH READ "3152-penalty-HAM"') && resendsItself('MATCH UNREAD x'));
for (const c of ['PLAY 1-60', 'STOP 1-60 MIX 0', 'STOP 1-60 MIX 800', 'PAUSE 1-20', 'MIXER 1 DUCK 0.20 300', 'MATCH SET HOME 2', 'SESSION NEW']) assert.ok(!resendsItself(c), c);
// Stop now cuts every sounding or covered lane, without a fade, the lowest first.
assert.deepEqual(stopNowCommands(playing), ['STOP 1-20 MIX 0', 'STOP 1-60 MIX 0', 'STOP 1-100 MIX 0', 'STOP 2-10 MIX 0']);
assert.deepEqual(stopNowCommands({ 1: {}, 2: {} }), []);
// The Songs drawer: LOADBG adds to the lane (no QUEUE any more); CLEAR lane n takes entry n off (1 is the cue).
assert.equal(addToLane('1-20', 'pause/warm up'), 'LOADBG 1-20 "pause/warm up"');
assert.equal(removeFromLane('1-20', 2), 'CLEAR 1-20 2');
console.log('rcp-web: parser, framing, stop per lane bottom-up, announce, pad taps, songs drawer and operator rules ok');
