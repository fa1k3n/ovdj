// Unit tests of the screen's RCP line parsing and framing: node dev/test.mjs
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { split, quote, Framer, anyDucked, announceCommands, stopCommands, padCommand, newGameCommand, resendsItself, stopNowCommands,
  stoppableLanes, stopOrder, alongside, isPreset, nextPresetLayer, presetClip, presetCommand, addToLane, removeFromLane, cueOnLane, padLayout, sheetDefaultHeight, personName, readoutOrder,
  lineupState, startOf, waveBars, setupNote } = createRequire(import.meta.url)('../app.js');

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
// STOP takes one lane (#36): Stop music stops each sounding or covered lane, the lowest layer first, so a covered
// lane (the break music under a goal song) is gone before the goal song stops and never comes back in between.
const chans = { 1: { duck: 1 }, 2: { duck: 1 } };
assert.deepEqual(stopCommands(chans), [], 'nothing sounds: nothing to stop');
const fg = { clip: 'x', position: 0, paused: false };
const playing = { 1: { duck: 1, layers: {
  10: { foreground: null, suspended: null, background: { clip: 'i' } },
  20: { foreground: null, suspended: fg },
  60: { foreground: fg, suspended: null },
  100: { foreground: { ...fg, paused: true }, suspended: null } } },
  2: { duck: 1, layers: { 10: { foreground: fg, suspended: null }, 20: { foreground: { ...fg, alongside: true }, suspended: null } } } };
assert.deepEqual(stoppableLanes(playing), ['1-20', '1-60', '1-100', '2-10', '2-20'], 'numeric order, covered, paused and alongside lanes too, not a cued one');
assert.deepEqual(stopCommands(playing), ['STOP 1-20 MIX 800', 'STOP 1-60 MIX 800', 'STOP 1-100 MIX 800', 'STOP 2-10 MIX 800', 'STOP 2-20 MIX 800']);
// Pressed again, undelivered ones go in the same order, once per lane.
assert.deepEqual(stopOrder(['STOP 1-60 MIX 800', 'STOP 1-20 MIX 800', 'STOP 1-60 MIX 800']), ['STOP 1-20 MIX 800', 'STOP 1-60 MIX 800']);
assert.equal(anyDucked(chans), false);
assert.deepEqual(announceCommands(chans, 20), ['MIXER 1 DUCK 0.20 300', 'MIXER 2 DUCK 0.20 300']);
assert.equal(anyDucked({ 1: { duck: 1 }, 2: { duck: 0.2 } }), true, 'one ducked channel counts');
assert.deepEqual(announceCommands({ 1: { duck: 1 }, 2: { duck: 0.2 } }, 20), ['MIXER 1 DUCK 1.0 800', 'MIXER 2 DUCK 1.0 800']);
// A tap on a playing pad stops it; on a covered, paused, cued or empty pad it plays.
assert.equal(padCommand('playing', '2-10'), 'STOP 2-10 MIX 800');
assert.equal(padCommand('playing', '1-60'), stopCommands(playing)[1], 'a tap stops as Stop music does');
for (const st of ['suspended', 'cued', 'empty']) assert.equal(padCommand(st, '1-60'), 'PLAY 1-60');
// The Crowd SFX pad plays ALONGSIDE: it mixes with what sounds on channel 2 instead of covering it.
for (const st of ['cued', 'empty']) assert.equal(padCommand(st, '2-10'), 'PLAY 2-10 ALONGSIDE');
assert.equal(alongside('1-60'), '');

// RW-21 No channels (no default.toml, #47) or no lanes: the screen says so instead of an empty page.
assert.equal(setupNote({}), 'No channels set up — see default.toml on the server');
assert.equal(setupNote(undefined), 'No channels set up — see default.toml on the server');
assert.equal(setupNote({ 1: { layers: {} }, 2: {} }), 'No lanes set up yet');
assert.equal(setupNote({ 1: { layers: {} }, 3: { layers: { 10: {} } } }), null, 'a lane on channel 3 is enough');

// New game: the session loaded, fresh; else a new one.
assert.equal(newGameCommand({ name: 'Final 3', modified: true }), 'SESSION LOAD "Final 3" FRESH');
assert.equal(newGameCommand({ name: null, modified: false }), 'SESSION NEW');
assert.equal(newGameCommand(null), 'SESSION NEW');
// Only read marks go again by themselves after a reconnect; music commands wait for the operator.
assert.ok(resendsItself('MATCH READ "3152-penalty-HAM"') && resendsItself('MATCH UNREAD x'));
for (const c of ['PLAY 1-60', 'STOP 1-60 MIX 0', 'STOP 1-60 MIX 800', 'PAUSE 1-20', 'MIXER 1 DUCK 0.20 300', 'MATCH SET HOME 2', 'SESSION NEW']) assert.ok(!resendsItself(c), c);
// Stop now cuts every sounding or covered lane, without a fade, the lowest first.
assert.deepEqual(stopNowCommands(playing), ['STOP 1-20 MIX 0', 'STOP 1-60 MIX 0', 'STOP 1-100 MIX 0', 'STOP 2-10 MIX 0', 'STOP 2-20 MIX 0']);
assert.deepEqual(stopNowCommands({ 1: {}, 2: {} }), []);

// RW-06: sound-effect pads are lanes 2-20 and up; 2-10 is the Crowd SFX slot pad.
assert.ok(isPreset(2, 20) && isPreset('2', '90'));
assert.ok(!isPreset(2, 10) && !isPreset(1, 60) && !isPreset(1, 20));
assert.equal(nextPresetLayer(['10']), 20);
assert.equal(nextPresetLayer(['10', '20', '40']), 50);
// A preset plays its one sound by name (so the cue stays) and ALONGSIDE (a horn over the cheer): its cue, else the
// last it played (Played is newest first); a tap while it plays stops it.
assert.equal(presetCommand({ background: { clip: 'sfx/goal-horn' }, played: [] }, '2-20'), 'PLAY 2-20 sfx/goal-horn ALONGSIDE');
assert.equal(presetCommand({ background: null, played: [{ clip: 'sfx/air horn' }, { clip: 'sfx/a' }] }, '2-30'), 'PLAY 2-30 "sfx/air horn" ALONGSIDE');
assert.equal(presetCommand({ foreground: { clip: 'sfx/a', paused: false }, background: { clip: 'sfx/a' } }, '2-20'), 'STOP 2-20 MIX 800');
assert.equal(presetCommand({ background: null, played: [] }, '2-20'), null, 'no sound: nothing to send');
assert.equal(presetClip(null), null);
// RW-08: every lane operation in one place.
// #36: LOADBG adds to a lane (no QUEUE); CLEAR lane n takes entry n off (1 is the cue); REPLACE swaps the cue.
assert.equal(addToLane('1-60', 'goals/a b'), 'LOADBG 1-60 "goals/a b"');
assert.equal(removeFromLane('1-60', 2), 'CLEAR 1-60 2');
assert.equal(cueOnLane('2-20', 'sfx/x'), 'LOADBG 2-20 sfx/x REPLACE');
// RW-05: slot pads 130–245 px a row; the preset row (54 px) only when the slot pads keep 130 px.
let L = padLayout(300, 984, 2, 6);
assert.deepEqual([L.show, L.slotH], [false, 272 + 0 + 28], 'no room: slot pads take it all');
L = padLayout(2 * 130 + 12 + 12 + 54, 984, 2, 6);
assert.deepEqual([L.show, L.slotH, L.across], [true, 272, 6], 'just room');
L = padLayout(2 * 130 + 12 + 12 + 53, 984, 2, 6);
assert.equal(L.show, false, 'one px short');
L = padLayout(1000, 1448, 2, 9);
assert.deepEqual([L.show, L.slotH, L.across], [true, 2 * 245 + 12, 9], 'capped at 245 px a row');
assert.equal(padLayout(1000, 500, 2, 3).across, 4, 'at least 4 across');
assert.equal(padLayout(1000, 984, 2, 0).show, false, 'no presets: no row');
// RW-10: the Game sheet's default: 5 event rows, 4 under 800 px.
assert.equal(sheetDefaultHeight(816), 300);
assert.equal(sheetDefaultHeight(768), 254);
// RW-12: line-ups in read-out order (goalies, lines, coaches last), forwards before defence, keys by number.
const P = (number, position, line) => ({ number, first: 'A', last: 'B' + number, position, line });
const order = readoutOrder({ players: [P(5, 'D', 1), P(19, 'F', 1), P(30, 'G', null), P(14, 'F', 2), P(1, 'G', null), P(8, 'F', 1)],
  coaches: [{ role: 'Head coach', name: 'Tränarsson, Kalle' }] });
assert.deepEqual(order.map(g => g.label), ['GOALIES', 'LINE 1', 'LINE 2', 'COACHES']);
assert.deepEqual(order[0].rows.map(r => r.number), [30, 1]);
assert.deepEqual(order[1].rows.map(r => r.number), [19, 8, 5]);
assert.deepEqual(order[3].rows[0], { key: 'c0', number: null, name: 'Kalle Tränarsson', pos: 'Head coach' });
assert.equal(order[1].rows[0].key, '#19');
assert.deepEqual(readoutOrder(null), []);
assert.equal(personName('Domarsson, Anna'), 'Anna Domarsson');
assert.equal(personName('Anna Domarsson'), 'Anna Domarsson');
// RW-13: not published early; missing from 10 min before the start.
const now = new Date(2026, 11, 20, 18, 22).getTime();
const start = startOf('18:30', now);
assert.equal(start - now, 8 * 60000);
assert.equal(startOf('', now), null);
assert.equal(lineupState(null, start, now), 'missing');
assert.equal(lineupState({ players: [] }, startOf('18:40', now), now), 'pending');
assert.equal(lineupState(null, null, now), 'pending', 'no start time: never "missing"');
assert.equal(lineupState({ players: [P(1, 'G', null)] }, start, now), 'ready');
// The waveform is the same for the same song.
assert.deepEqual(waveBars('goals/a', 10), waveBars('goals/a', 10));
assert.ok(waveBars('goals/a', 50).every(h => h >= 18 && h <= 90));
console.log('rcp-web: parser, framing, stop, announce, pad taps, operator rules, presets, pad layout, line-ups ok');
