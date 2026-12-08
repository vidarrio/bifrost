// Keyboard and mouse behaviour of the shared dropdown (src/render/dropdown.js),
// wired up the way each page does it: bifAutocomplete for the activity log's
// filter, bifHintSearch for the game page's hint search. A Rust test
// (`dropdown_pages_load_its_script_and_markup`) checks that the pages load the
// script and render the markup these tests assume.
// Run with `node --test tests/js/*.test.mjs`.
//
// A browser isn't needed: the dropdown uses only a few DOM calls, which the
// fake elements below provide.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const SRC = readFileSync(new URL('../../src/render/dropdown.js', import.meta.url), 'utf8');

class El {
  constructor() {
    this.children = [];
    this.className = '';
    this.text = '';
    this.value = '';
    this.listeners = {};
    this.focused = 0;
  }
  addEventListener(type, f) {
    (this.listeners[type] ||= []).push(f);
  }
  fire(type, props = {}) {
    const ev = { type, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, ...props };
    for (const f of this.listeners[type] || []) f(ev);
    return ev;
  }
  set textContent(v) {
    this.children = [];
    this.text = v;
  }
  get textContent() {
    return this.text;
  }
  appendChild(c) {
    this.children.push(c);
  }
  querySelector(q) {
    assert.equal(q, '.sel');
    return this.children.find((c) => c.className.split(' ').includes('sel')) || null;
  }
  scrollIntoView() {}
  // Like a browser's: fires `focus` (the field here is never focused already
  // when a test calls this).
  focus() {
    this.focused++;
    this.fire('focus');
  }
}

// The dropdown.js globals in a fresh context, with timers run by hand. `doc`
// is what the page's `document` offers besides createElement.
function load(doc) {
  const timers = [];
  const ctx = {
    document: { createElement: () => new El(), ...doc },
    window: {},
    setTimeout: (f) => timers.push(f),
  };
  vm.createContext(ctx);
  vm.runInContext(SRC, ctx);
  ctx.runTimers = () => timers.splice(0).forEach((f) => f());
  return ctx;
}

// A log filter field (`input[data-ac]`) and the `.acbox` beside it.
function filterField() {
  const inp = new El();
  const box = new El();
  inp.parentNode = { querySelector: (q) => (q === '.acbox' ? box : null) };
  return { inp, box };
}

// One page's field and list, wired up the way that page does it:
// BIF_PLAYER_LIST is the log filter, BIF_ITEM_LIST the hint search, and
// BIF_MOD_LIST a season's add-a-co-moderator field.
function setup(preset, names) {
  let ctx, inp, box, handle, setPool;
  if (preset === 'BIF_PLAYER_LIST') {
    ({ inp, box } = filterField());
    ctx = load({ querySelectorAll: (q) => (assert.equal(q, 'input[data-ac]'), [inp]) });
    setPool = (n) => (ctx.window.bifPlayers = n);
    setPool(names);
    ctx.bifAutocomplete();
  } else if (preset === 'BIF_MOD_LIST') {
    inp = new El();
    box = new El();
    const ids = { modname: inp, modmatches: box };
    ctx = load({ getElementById: (id) => ids[id] });
    let pool = names;
    setPool = (n) => (pool.splice(0, pool.length, ...n));
    handle = ctx.bifModSuggest(pool);
  } else {
    inp = new El();
    box = new El();
    const ids = { hintq: inp, hintmatches: box };
    ctx = load({ getElementById: (id) => ids[id] });
    setPool = (n) => (ctx.ITEMS = n);
    setPool(names);
    handle = ctx.bifHintSearch();
  }
  const shown = () => box.children.map((c) => c.textContent);
  const selected = () => box.children.findIndex((c) => c.className.split(' ').includes('sel'));
  const type = (v) => {
    inp.value = v;
    inp.fire('input');
  };
  const key = (k) => inp.fire('keydown', { key: k });
  return { ctx, inp, box, setPool, handle, shown, selected, type, key };
}

const PLAYERS = ['Ann', 'Bob', 'Dana', 'Eve', 'Fay', 'Gus', 'Hal', 'Ida', 'Jo', 'Kai'];

test('player list: focus opens the first names, nothing highlighted', () => {
  const t = setup('BIF_PLAYER_LIST', PLAYERS);
  t.inp.fire('focus');
  assert.deepEqual(t.shown(), PLAYERS.slice(0, 8));
  assert.equal(t.selected(), -1);
  assert.ok(t.box.children.every((c) => c.className === 'aci'));
});

test('player list: matches the text anywhere in a name, ignoring case', () => {
  const t = setup('BIF_PLAYER_LIST', PLAYERS);
  t.type(' AN ');
  assert.deepEqual(t.shown(), ['Ann', 'Dana']);
  t.type('a n');
  assert.deepEqual(t.shown(), [], 'the whole text has to match, not each word');
});

test('player list: arrows stop at the ends, Enter takes the highlighted name', () => {
  const t = setup('BIF_PLAYER_LIST', PLAYERS);
  t.type('a');
  assert.deepEqual(t.shown(), ['Ann', 'Dana', 'Fay', 'Hal', 'Ida', 'Kai']);
  assert.ok(!t.key('Enter').defaultPrevented, 'with nothing highlighted, Enter submits');
  assert.ok(t.key('ArrowUp').defaultPrevented);
  assert.equal(t.selected(), 0, '↑ from nothing highlights the first');
  t.key('ArrowUp');
  assert.equal(t.selected(), 0);
  for (let i = 0; i < 9; i++) t.key('ArrowDown');
  assert.equal(t.selected(), 5, '↓ stops at the last');
  assert.ok(!t.key('Tab').defaultPrevented, 'Tab moves focus on as usual');
  assert.equal(t.selected(), 5);
  assert.ok(t.key('Enter').defaultPrevented, "Enter doesn't also submit");
  assert.equal(t.inp.value, 'Kai');
  assert.deepEqual(t.shown(), []);
});

test('player list: typing clears the highlight', () => {
  const t = setup('BIF_PLAYER_LIST', PLAYERS);
  t.type('a');
  t.key('ArrowDown');
  t.key('ArrowDown');
  t.type('an');
  assert.equal(t.selected(), -1);
});

test('player list: closes a moment after the field loses focus', () => {
  const t = setup('BIF_PLAYER_LIST', PLAYERS);
  t.inp.fire('focus');
  t.inp.fire('blur');
  assert.equal(t.shown().length, 8, 'still open, so a click on a name lands');
  t.ctx.runTimers();
  assert.deepEqual(t.shown(), []);
  assert.ok(!t.key('Enter').defaultPrevented, 'keys pass through once closed');
});

test('item list: an empty field lists nothing, and focus opens nothing', () => {
  const t = setup('BIF_ITEM_LIST', ['Sword', 'Shield']);
  t.inp.fire('focus');
  assert.deepEqual(t.shown(), []);
  t.type('   ');
  assert.deepEqual(t.shown(), []);
  t.inp.fire('blur');
  t.type('s');
  t.ctx.runTimers();
  assert.deepEqual(t.shown(), ['Sword', 'Shield'], "losing focus doesn't close it");
});

test('item list: every word has to appear, in any order', () => {
  const t = setup('BIF_ITEM_LIST', ['Iron Sword', 'Iron Shield', 'Sword of Fire', 'Fire Rod']);
  t.type('sw IRON');
  assert.deepEqual(t.shown(), ['Iron Sword']);
  t.type('fire');
  assert.deepEqual(t.shown(), ['Sword of Fire', 'Fire Rod']);
  assert.ok(t.box.children.every((c) => c.className.split(' ')[0] === 'match'));
});

test('item list: highlights the first match, arrows wrap, Tab takes it', () => {
  const t = setup('BIF_ITEM_LIST', ['Bow', 'Bomb', 'Boots']);
  t.type('bo');
  assert.equal(t.selected(), 0);
  assert.ok(t.key('ArrowUp').defaultPrevented);
  assert.equal(t.selected(), 2, '↑ from the first wraps to the last');
  t.key('ArrowDown');
  assert.equal(t.selected(), 0, '↓ from the last wraps to the first');
  t.key('ArrowDown');
  assert.ok(!t.key('Enter').defaultPrevented, 'Enter submits the hint form');
  assert.ok(t.key('Tab').defaultPrevented);
  assert.equal(t.inp.value, 'Bomb');
  assert.deepEqual(t.shown(), []);
  assert.ok(!t.key('Tab').defaultPrevented, 'once closed, Tab moves focus on');
});

test('item list: at most 15 matches, from the pool as it is now', () => {
  const many = Array.from({ length: 20 }, (_, i) => `Key ${i}`);
  const t = setup('BIF_ITEM_LIST', many);
  t.type('key');
  assert.deepEqual(t.shown(), many.slice(0, 15));
  t.setPool(['Key A']);
  t.type('key');
  assert.deepEqual(t.shown(), ['Key A']);
});

for (const preset of ['BIF_PLAYER_LIST', 'BIF_ITEM_LIST', 'BIF_MOD_LIST']) {
  test(`${preset}: a click takes a match and keeps focus in the field`, () => {
    const t = setup(preset, ['Alpha', 'Alpine']);
    t.type('alp');
    const ev = t.box.children[1].fire('mousedown');
    assert.ok(ev.defaultPrevented, "the field doesn't lose focus");
    assert.equal(t.inp.value, 'Alpine');
    assert.deepEqual(t.shown(), []);
  });

  test(`${preset}: Escape closes`, () => {
    const t = setup(preset, ['Alpha', 'Alpine']);
    t.type('alp');
    t.key('Escape');
    assert.deepEqual(t.shown(), []);
    assert.ok(!t.key('ArrowDown').defaultPrevented);
  });
}

test('item list: a click after the field lost focus puts focus back', () => {
  const t = setup('BIF_ITEM_LIST', ['Bow', 'Bomb']);
  t.type('bo');
  t.inp.fire('blur');
  t.ctx.runTimers();
  assert.deepEqual(t.shown(), ['Bow', 'Bomb'], 'still open');
  t.box.children[1].fire('mousedown');
  assert.equal(t.inp.value, 'Bomb');
  assert.equal(t.inp.focused, 1);
  assert.deepEqual(t.shown(), []);
});

test("player list: a click doesn't refocus the field, which would reopen it", () => {
  const t = setup('BIF_PLAYER_LIST', PLAYERS);
  t.inp.fire('focus');
  t.box.children[1].fire('mousedown');
  assert.equal(t.inp.value, 'Bob');
  assert.equal(t.inp.focused, 0);
  assert.deepEqual(t.shown(), []);
});

test('item list: the hint form can close it', () => {
  const t = setup('BIF_ITEM_LIST', ['Alpha', 'Alpine']);
  t.type('alp');
  t.handle.close();
  assert.deepEqual(t.shown(), []);
  assert.ok(!t.key('Tab').defaultPrevented);
});

test('player list: every filter field gets a list, without players too', () => {
  const a = filterField();
  const b = filterField();
  const lone = new El();
  lone.parentNode = { querySelector: () => null };
  const ctx = load({ querySelectorAll: () => [a.inp, lone, b.inp] });
  ctx.bifAutocomplete();
  a.inp.fire('focus');
  assert.deepEqual(a.box.children, [], 'no window.bifPlayers: an empty list');
  ctx.window.bifPlayers = ['Ann', 'Bob'];
  a.inp.fire('focus');
  b.inp.value = 'b';
  b.inp.fire('input');
  assert.deepEqual(a.box.children.map((c) => c.textContent), ['Ann', 'Bob']);
  assert.deepEqual(b.box.children.map((c) => c.textContent), ['Bob']);
  lone.fire('focus');
});

const MODS = ['alice', 'albert', 'bob', 'root'];

test('moderator list: focus opens the names, styled like the player list, nothing highlighted', () => {
  const t = setup('BIF_MOD_LIST', [...MODS]);
  t.inp.fire('focus');
  assert.deepEqual(t.shown(), MODS);
  assert.equal(t.selected(), -1);
  assert.ok(t.box.children.every((c) => c.className === 'aci'));
  assert.ok(!t.key('Enter').defaultPrevented, 'with nothing typed, Enter submits as usual');
});

test('moderator list: typing highlights the first match, and Tab fills it in', () => {
  const t = setup('BIF_MOD_LIST', [...MODS]);
  t.type('AL');
  assert.deepEqual(t.shown(), ['alice', 'albert']);
  assert.equal(t.selected(), 0);
  t.key('ArrowDown');
  assert.ok(t.key('Tab').defaultPrevented);
  assert.equal(t.inp.value, 'albert');
  assert.deepEqual(t.shown(), []);
  assert.ok(!t.key('Tab').defaultPrevented, 'once filled in, Tab moves focus on');
});

test('moderator list: Enter fills in the highlighted name, and the next Enter adds them', () => {
  const t = setup('BIF_MOD_LIST', [...MODS]);
  t.type('ro');
  assert.ok(t.key('Enter').defaultPrevented, "the first Enter doesn't submit");
  assert.equal(t.inp.value, 'root');
  assert.deepEqual(t.shown(), []);
  assert.ok(!t.key('Enter').defaultPrevented, 'the second one does');
});

test('moderator list: arrows stop at the ends; no match lets Enter submit', () => {
  const t = setup('BIF_MOD_LIST', [...MODS]);
  t.type('o');
  assert.deepEqual(t.shown(), ['bob', 'root']);
  t.key('ArrowDown');
  t.key('ArrowDown');
  assert.equal(t.selected(), 1);
  t.key('ArrowUp');
  t.key('ArrowUp');
  assert.equal(t.selected(), 0);
  t.type('zed');
  assert.deepEqual(t.shown(), []);
  assert.ok(!t.key('Enter').defaultPrevented);
});

test('moderator list: a whole name typed is highlighted, not a longer one containing it', () => {
  const t = setup('BIF_MOD_LIST', ['brian', 'ian', 'iana', 'adrian']);
  t.type('ian');
  assert.deepEqual(t.shown(), ['ian', 'iana', 'brian', 'adrian'], 'exact, then starts with, then the rest in order');
  assert.equal(t.selected(), 0);
  t.key('Enter');
  assert.equal(t.inp.value, 'ian');
  t.type('IA');
  assert.deepEqual(t.shown(), ['ian', 'iana', 'brian', 'adrian'], 'no exact match: names starting with it come first');
});

test('moderator list: the exact match is listed even past the first 8 matches', () => {
  const many = Array.from({ length: 10 }, (_, i) => `xbo${i}`).concat(['bo']);
  const t = setup('BIF_MOD_LIST', many);
  t.type('bo');
  assert.equal(t.shown()[0], 'bo');
  assert.equal(t.shown().length, 8);
});

test("item list: matches keep the list's order (it isn't ranked)", () => {
  const t = setup('BIF_ITEM_LIST', ['Sword of Fire', 'Fire', 'Fire Rod']);
  t.type('fire');
  assert.deepEqual(t.shown(), ['Sword of Fire', 'Fire', 'Fire Rod']);
});
