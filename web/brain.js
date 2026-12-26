'use strict';
const byId = id => document.getElementById(id);
const colors = { Ocean: [27, 66, 72], Beach: [206, 183, 133], Meadow: [133, 158, 101], Forest: [61, 102, 75], Highland: [151, 149, 126] };
const doing = { Exploring: 'walking', Eating: 'eating', Drinking: 'drinking', Resting: 'resting', Dead: 'dead' };
// Direction numbers from the simulation: +x, +y, -x, -y.
const ways = ['east', 'south', 'west', 'north'];
const SIGHT = 3;
const senseNames = ['', 'hunger', 'thirst', 'tiredness', 'health', 'daylight', 'warmth', 'carried food', 'carried water',
  'food underfoot', 'water underfoot', ...['food', 'water'].flatMap(thing => ways.map(way => `${thing} to the ${way}`)),
  ...ways.map(way => `blocked ground to the ${way}`), ...ways.map(way => `its own step ${way}`)];
const island = byId('island'), brain = byId('brain');
const backdrop = document.createElement('canvas');
let map, links, state, selected = 0, playing = true, busy = false, timer;
let odd = null;
let trail = [], usual = null, places = [];

async function request(path, method = 'GET') {
  const response = await fetch(path, { method, headers: method === 'POST' ? { 'X-Genesis-Control': '1' } : {} });
  if (!response.ok) throw new Error(await response.text());
  return response.json();
}

function buildTerrain() {
  backdrop.width = backdrop.height = map.width * 8;
  const ink = backdrop.getContext('2d');
  map.tiles.forEach((tile, i) => {
    const x = i % map.width, y = Math.floor(i / map.width);
    const above = map.tiles[y ? i - map.width : i];
    const light = tile.biome === 'Ocean' ? Math.max(-13, tile.elevation * 24) : (tile.elevation - above.elevation) * 160 + tile.elevation * 10;
    ink.fillStyle = `rgb(${colors[tile.biome].map(c => c + light).join(',')})`;
    ink.fillRect(x * 8, y * 8, 8, 8);
  });
}

function prepare(canvas) {
  const { width, height } = canvas.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  const w = Math.round(width * dpr), h = Math.round(height * dpr);
  if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
  const ink = canvas.getContext('2d');
  ink.setTransform(dpr, 0, 0, dpr, 0, 0);
  ink.clearRect(0, 0, width, height);
  return [ink, width];
}

function drawIsland() {
  const [ink, size] = prepare(island);
  const cell = size / map.width;
  const at = i => [(i % map.width + .5) * cell, (Math.floor(i / map.width) + .5) * cell];
  const dot = (i, r, fill, edge) => {
    ink.beginPath(); ink.arc(...at(i), r, 0, 7); ink.fillStyle = fill; ink.fill();
    if (edge) { ink.strokeStyle = edge; ink.lineWidth = 1; ink.stroke(); }
  };
  ink.drawImage(backdrop, 0, 0, size, size);
  ink.fillStyle = `rgba(11,29,50,${.4 * (1 - Math.min(1, state.conditions.daylight * 1.65))})`;
  ink.fillRect(0, 0, size, size);
  map.tiles.forEach((tile, i) => { if (tile.spring) dot(i, Math.max(3, cell * .5), '#79e6ed', '#123'); });
  const side = Math.max(6, cell * .95);
  for (const i of state.food) {
    const [x, y] = at(i);
    ink.fillStyle = '#d92f3a'; ink.fillRect(x - side / 2, y - side / 2, side, side);
    ink.strokeStyle = '#fff'; ink.lineWidth = 1; ink.strokeRect(x - side / 2, y - side / 2, side, side);
  }
  trail.forEach((i, k) => dot(i, Math.max(1.2, cell * .18), `rgba(255,255,255,${.15 + .6 * k / trail.length})`));
  for (const a of state.agents) if (a.id !== selected) dot(a.position, Math.max(3.4, cell * .42), a.activity === 'Dead' ? '#6b6f6c' : '#ffcc8a', '#2b1c08');
  for (const a of state.agents) if (a.surprised) {
    ink.beginPath(); ink.arc(...at(a.position), Math.max(8, cell * 1.15), 0, 7);
    ink.strokeStyle = '#ff2d3d'; ink.lineWidth = 2.5; ink.stroke();
  }
  const chosen = state.agents[selected];
  const [x, y] = at(chosen.position), reach = (SIGHT + .5) * cell;
  // Sight is counted in steps, so it covers a diamond.
  ink.beginPath(); ink.moveTo(x, y - reach); ink.lineTo(x + reach, y); ink.lineTo(x, y + reach); ink.lineTo(x - reach, y); ink.closePath();
  ink.strokeStyle = '#fff'; ink.lineWidth = 1.5; ink.stroke();
  if (odd?.kind === 'giant') {
    const [gx, gy] = at(odd.from), r = cell * 2.2, away = gy > size / 2 ? -1 : 1;
    const cy = gy + away * cell * 4;
    ink.fillStyle = '#5b2a86'; ink.strokeStyle = '#fff'; ink.lineWidth = 2;
    ink.beginPath(); ink.arc(gx, cy, r, 0, 7); ink.fill(); ink.stroke();
    ink.fillStyle = '#ffe45c';
    for (const side of [-1, 1]) { ink.beginPath(); ink.arc(gx + side * r * .38, cy - r * .15, r * .17, 0, 7); ink.fill(); }
  }
  if (odd?.kind === 'lure') {
    const [dx, dy] = [[1, 0], [0, 1], [-1, 0], [0, -1]][odd.way], cx = x + dx * reach, cy = y + dy * reach;
    ink.beginPath();
    for (let k = 0; k < 16; k++) { const r = cell * (k % 2 ? .7 : 1.6), a = k * Math.PI / 8; ink.lineTo(cx + r * Math.cos(a), cy + r * Math.sin(a)); }
    ink.closePath(); ink.fillStyle = '#ffd92e'; ink.fill(); ink.strokeStyle = '#7a4b00'; ink.lineWidth = 1.5; ink.stroke();
  }
  dot(chosen.position, Math.max(5, cell * .62), chosen.activity === 'Dead' ? '#6b6f6c' : '#ffcc8a', '#000');
  ink.font = '700 13px "Trebuchet MS", system-ui, sans-serif';
  const label = ink.measureText(chosen.name).width + 10, left = Math.min(size - label - 2, Math.max(2, x - label / 2));
  const top = y - reach - 24 < 2 ? y + reach + 4 : y - reach - 24;
  ink.fillStyle = '#183a36'; ink.fillRect(left, top, label, 20);
  ink.fillStyle = '#fff'; ink.fillText(chosen.name, left + 5, top + 14);
}

function drawBrain() {
  const [ink, size] = prepare(brain);
  const units = state.brain?.units ?? [];
  const n = units.length || places.length || 219;
  byId('size').textContent = units.length ? `, ${n.toLocaleString('en')} units` : '';
  const small = Math.sqrt(219 / n);
  if (places.length !== n) places = Array.from({ length: n }, (_, i) => {
    const r = Math.sqrt((i + .5) / n) * .47, a = i * 2.399963;
    return [.5 + r * Math.cos(a), .5 + r * Math.sin(a)];
  });
  const shift = i => units.length ? Math.max(-1, Math.min(1, (units[i] - usual.mean[i]) / (2.5 * Math.sqrt(usual.spread[i]) + .01))) : 0;
  ink.lineWidth = .7;
  for (const [a, b] of links) {
    const both = Math.min(Math.abs(shift(a)), Math.abs(shift(b)));
    ink.strokeStyle = `rgba(24,45,40,${.07 + .5 * both})`;
    ink.beginPath(); ink.moveTo(places[a][0] * size, places[a][1] * size); ink.lineTo(places[b][0] * size, places[b][1] * size); ink.stroke();
  }
  for (let i = 0; i < n; i++) {
    const s = shift(i), to = s > 0 ? [217, 108, 20] : [31, 111, 156], m = Math.abs(s);
    ink.beginPath(); ink.arc(places[i][0] * size, places[i][1] * size, (size * .0125 + m * size * .006) * small, 0, 7);
    ink.fillStyle = `rgb(${[222, 229, 221].map((c, k) => c + (to[k] - c) * m).join(',')})`;
    ink.fill(); ink.strokeStyle = '#6f8479'; ink.lineWidth = .6; ink.stroke();
  }
}

// Keeps each unit's running average, so the picture shows change and not a fixed level.
function learnUsual(units) {
  if (!units.length) { usual = null; return; }
  if (!usual || usual.agent !== selected) usual = { agent: selected, mean: [...units], spread: units.map(() => .002) };
  units.forEach((x, i) => {
    const d = x - usual.mean[i];
    usual.mean[i] += .04 * d;
    usual.spread[i] += .04 * (d * d - usual.spread[i]);
  });
}

function seenText(four, here) {
  if (here) return ['here', 1];
  const best = four.indexOf(Math.max(...four));
  return four[best] > 0 ? [ways[best], four[best]] : ['not in sight', 0];
}

function drawPanel() {
  const a = state.agents[selected], dead = a.activity === 'Dead', s = state.brain?.senses;
  byId('who').textContent = `${a.name}'s brain`;
  byId('doing').textContent = dead ? `Died on day ${Math.floor(a.died_at / 144) + 1}` : `Now ${doing[a.activity] ?? a.activity}, health ${Math.round(a.health * 100)}%`;
  const [food, foodNear] = s ? seenText(s.slice(11, 15), s[9]) : ['–', 0];
  const [water, waterNear] = s ? seenText(s.slice(15, 19), s[10]) : ['–', 0];
  const rows = [['Hunger', a.hunger], ['Thirst', a.thirst], ['Tiredness', a.fatigue], ['Daylight', state.conditions.daylight],
    ['Food', foodNear, food, 'food'], ['Water', waterNear, water, 'water']];
  byId('senses').innerHTML = rows.map(([name, value, text, kind]) =>
    `<div class="bar ${kind ?? ''}"><b><span style="all:unset">${name}</span><span style="all:unset">${text ?? Math.round(value * 100) + '%'}</span></b><span><i style="width:${value * 100}%"></i></span></div>`).join('');
  const scores = state.brain?.scores;
  const best = scores && !dead ? state.brain.action : -1;
  const own = scores ? scores.indexOf(Math.max(...scores)) : -1;
  // Eating and drinking happen without asking the brain.
  const automatic = a.activity === 'Eating' || a.activity === 'Drinking';
  const on = automatic ? -1 : best;
  const cells = [null, [3, 'North'], null, [2, 'West'], [4, 'Rest'], [0, 'East'], null, [1, 'South'], null];
  byId('pad').innerHTML = cells.map(c => c ? `<div class="${c[0] === on ? 'on' : ''}">${c[1]}</div>` : '<span></span>').join('');
  byId('choice-text').textContent = dead ? 'No more choices.' : automatic ? `${a.activity} is automatic. The brain waits.`
    : best < 0 ? 'Waiting for the first step.' : (best === 4 ? 'Stay and rest' : `Walk ${ways[best]}`)
      + (own !== best ? `. Surprise took over: the brain alone would ${own === 4 ? 'rest' : `walk ${ways[own]}`}.` : '');
  byId('reaction').value = state.reaction;
  byId('reactions').textContent = state.reaction === 'none' ? 'Surprise only watches now.'
    : `${a.name} has reacted ${state.brain.reactions} times. It gets used to surprises that repeat. We wrote this rule; the brain did not invent it.`;
  const alive = state.agents.filter(p => p.activity !== 'Dead').length;
  byId('alive').textContent = `Inhabitants: ${alive} of ${state.agents.length} alive`;
  const c = state.conditions;
  byId('clock').textContent = `Day ${Math.floor(state.tick / 144) + 1}, ${String(Math.floor(c.minute / 60) % 24).padStart(2, '0')}:${String(c.minute % 60).padStart(2, '0')}`;
  if (!alive && playing) setPlaying(false);
  byId('play').disabled = byId('step').disabled = !alive;
  byId('status').textContent = !alive ? 'Everyone has died. Start a new island.' : playing ? 'Running live' : 'Paused';
}

const latest = live => live.brain?.surprises?.at(-1);
const surpriseNow = live => { const s = latest(live); return s && s.tick === live.tick ? s : null; };
const percent = x => `${Math.round(Math.max(0, x) * 100)}%`;

function drawSurprise() {
  const canvas = byId('surprise'), [ink, width] = prepare(canvas), height = canvas.getBoundingClientRect().height;
  const limit = state.brain?.surprise_limit, text = byId('surprise-text');
  text.className = '';
  if (!limit) { text.textContent = 'This brain has not learned to predict its senses.'; return; }
  // Each limit is one third of the height. Higher bars are cut and labelled.
  const unit = height / 3, bottom = height - 1, slot = width / 72;
  ink.fillStyle = '#dce5dc'; ink.fillRect(0, bottom - unit, width, unit);
  const list = state.brain.surprises.filter(s => state.tick - s.tick < 72);
  for (const s of list) {
    const tall = s.amount / limit * unit, x = width - (state.tick - s.tick + 1) * slot, over = s.amount > limit;
    ink.fillStyle = over ? '#d92f3a' : '#5d7c70';
    ink.fillRect(x + 1, bottom - Math.min(tall, height), slot - 2, Math.min(tall, height));
  }
  ink.fillStyle = '#2c443d'; ink.font = '12px "Trebuchet MS", system-ui, sans-serif';
  ink.fillText('limit of normal life', 4, bottom - unit - 5);
  const now = surpriseNow(state);
  if (state.agents[selected].activity === 'Dead') text.textContent = 'No more predictions.';
  else if (!now) text.textContent = 'No prediction to check in this step.';
  else if (now.amount <= limit) text.textContent = 'Now: about what it expected.';
  else {
    text.className = 'high';
    text.textContent = `Surprised! ${(now.amount / limit).toFixed(1)}× the limit. Mostly ${senseNames[now.sense]}: expected ${percent(now.expected)}, got ${percent(now.sensed)}.`;
  }
}

function drawPeople() {
  const box = byId('people');
  if (box.children.length !== state.agents.length) {
    box.replaceChildren(...state.agents.map(a => {
      const b = document.createElement('button');
      b.onclick = () => choose(a.id);
      return b;
    }));
  }
  state.agents.forEach((a, i) => {
    const b = box.children[i], dead = a.activity === 'Dead';
    if (b.textContent !== a.name) b.textContent = a.name;
    b.className = dead ? 'dead' : '';
    b.title = dead ? 'Dead' : `Health ${Math.round(a.health * 100)}%`;
    b.style.borderLeftColor = dead ? '#8b918d' : a.health > .6 ? '#2f8f5b' : a.health > .3 ? '#d08a1d' : '#b8341f';
    b.setAttribute('aria-pressed', i === selected);
  });
}

function show(next) {
  state = next;
  learnUsual(state.brain?.units ?? []);
  const here = state.agents[selected].position;
  if (trail.at(-1) !== here) trail.push(here);
  trail = trail.slice(-40);
  drawIsland(); drawPanel(); drawBrain(); drawSurprise(); drawPeople();
  byId('reset').disabled = byId('reaction').disabled = false;
  document.querySelectorAll('#people button').forEach(b => { b.disabled = false; });
  const dead = state.agents[selected].activity === 'Dead';
  document.querySelectorAll('[data-odd]').forEach(b => { b.disabled = dead; });
}

async function run(path, method) {
  if (busy) return;
  busy = true;
  try { show(await request(path, method)); }
  catch (error) { setPlaying(false); byId('status').textContent = `Stopped: ${error.message}`; }
  finally { busy = false; }
}

// What the chosen one did in this step.
function act(live) {
  const a = live.agents[selected].activity;
  if (a === 'Dead') return ['✕', 'dead'];
  if (a === 'Eating') return ['eat', 'eat'];
  if (a === 'Drinking') return ['drink', 'drink'];
  const best = live.brain.action;
  return best === 4 ? ['zz', 'rest'] : [['→', '↓', '←', '↑'][best], ways[best]];
}

function reaction(kind, frames, done) {
  const row = side => frames.slice(0, done).map(f => {
    const [mark, word] = act(f[side]), differs = side === 'with' && word !== act(f.without)[1];
    return `<td class="${differs ? 'differs' : ''}" title="${word}">${mark}</td>`;
  }).join('');
  const limit = frames[0].with.brain.surprise_limit;
  const shocks = side => limit ? frames.slice(0, done).map(f => {
    const s = surpriseNow(f[side]), size = s ? s.amount / limit : null;
    return `<td class="${size > 1 ? 'shock' : ''}">${size === null ? '–' : size < 10 ? size.toFixed(1) : Math.round(size)}</td>`;
  }).join('') : '';
  const start = kind === 'vanish' ? 4 : 0;
  if (done <= start) { byId('odd-result').textContent = 'It gets food all around. In a few steps the food will disappear…'; return; }
  const { with: a, without: b } = frames[start];
  const changed = a.brain.units.filter((u, i) => Math.abs(u - b.brain.units[i]) > .05).length;
  const steps = frames.filter(f => act(f.with)[1] !== act(f.without)[1]).length;
  const name = a.agents[selected].name;
  const story = {
    feast: 'It senses only the nearest food, so a hundred meals look the same as one.',
    lure: 'The signal is about 7 times stronger than real food can be. There is no food there.',
    vanish: 'In step 5 all the food around it was gone. In the copy, the food stayed.',
    giant: 'It has no sense for a giant, so the giant does not exist for this brain.',
  }[kind];
  byId('odd-result').innerHTML = `<strong>${start ? 'When it disappeared' : 'First step'}: ${changed} of ${a.brain.units.length.toLocaleString('en')} units changed clearly.</strong> ${story}
    <table><tr><th>With it</th>${row('with')}</tr><tr><th>Without it</th>${row('without')}</tr>
    <tr><th>Surprise with it</th>${shocks('with')}</tr><tr><th>Surprise without it</th>${shocks('without')}</tr></table>
    Surprise above 1 (red) is rare in normal life.<br>
    ${done < frames.length ? 'Watching…' : steps ? `${name} acted differently in ${steps} of 12 steps (yellow).` : `${name} did exactly the same in all 12 steps.`}`;
}

async function showOddity(kind) {
  setPlaying(false);
  while (busy) await new Promise(r => setTimeout(r, 20));
  busy = true;
  lock();
  try {
    const shown = await request(`/api/live-odd/${kind}/${selected}`, 'POST');
    odd = { kind, from: shown.from, way: shown.way };
    for (let k = 0; k < shown.frames.length; k++) {
      show(shown.frames[k].with);
      lock();
      reaction(kind, shown.frames, k + 1);
      await new Promise(r => setTimeout(r, 550));
    }
  } catch (error) { byId('odd-result').textContent = `Stopped: ${error.message}`; }
  finally { odd = null; busy = false; if (state) show(state); }
}

const controls = () => document.querySelectorAll('[data-odd], #play, #step, #reset, #reaction, #people button');
function lock() { controls().forEach(b => { b.disabled = true; }); }

const advance = ticks => run(`/api/live-step/${ticks}/${selected}`, 'POST');

function setPlaying(on) {
  playing = on;
  clearInterval(timer);
  if (on) timer = setInterval(() => { if (!document.hidden) advance(+byId('speed').value); }, 350);
  byId('play').textContent = on ? 'Pause' : 'Run';
  if (state) byId('status').textContent = on ? 'Running live' : 'Paused';
}

async function choose(id) {
  while (busy) await new Promise(r => setTimeout(r, 20));
  selected = id; trail = []; usual = null;
  await run(`/api/live/${id}`);
}

byId('play').onclick = () => setPlaying(!playing);
document.querySelectorAll('[data-odd]').forEach(b => { b.onclick = () => showOddity(b.dataset.odd); });
byId('reaction').onchange = async event => {
  const name = event.target.value;
  while (busy) await new Promise(r => setTimeout(r, 20));
  run(`/api/live-reaction/${name}/${selected}`, 'POST');
};
byId('step').onclick = () => { setPlaying(false); advance(1); };
byId('reset').onclick = async () => {
  while (busy) await new Promise(r => setTimeout(r, 20));
  busy = true;
  try {
    const next = await request(`/api/live-reset/${Math.floor(Math.random() * 1e6)}`, 'POST');
    map = await request('/api/map');
    buildTerrain();
    selected = 0; trail = []; usual = null;
    show(next); setPlaying(true);
  } catch (error) { byId('status').textContent = `Stopped: ${error.message}`; }
  finally { busy = false; }
};
island.onclick = event => {
  if (!state || odd) return;
  const box = island.getBoundingClientRect(), cell = box.width / map.width;
  const x = (event.clientX - box.left) / cell - .5, y = (event.clientY - box.top) / cell - .5;
  const far = a => Math.hypot(a.position % map.width - x, Math.floor(a.position / map.width) - y);
  const nearest = [...state.agents].sort((a, b) => far(a) - far(b))[0];
  if (far(nearest) < 3) choose(nearest.id);
};
addEventListener('resize', () => { if (state) { drawIsland(); drawBrain(); drawSurprise(); } });

(async () => {
  try {
    [map, links] = await Promise.all([request('/api/map'), request('/api/links')]);
    buildTerrain();
    await run('/api/live/0');
    setPlaying(true);
  } catch (error) { byId('status').textContent = `Could not connect: ${error.message}`; }
})();
