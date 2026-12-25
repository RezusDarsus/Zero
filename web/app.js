'use strict';

const byId = id => document.getElementById(id);
const canvas = byId('map');
const ctx = canvas.getContext('2d');
const backdrop = document.createElement('canvas');
const base = backdrop.getContext('2d');
const colors = {
  Ocean: [27, 66, 72], Beach: [206, 183, 133], Meadow: [133, 158, 101],
  Forest: [61, 102, 75], Highland: [151, 149, 126],
};
const springColor = '#79e6ed';
const personColor = '#ffcc8a';
const resourceColors = { food: '#e7ad5e', timber: '#a2e87f', stone: '#e1d9f3' };
const activities = {
  Exploring: 'Exploring', SeekingFood: 'Seeking food', SeekingWater: 'Seeking water',
  Eating: 'Eating', Drinking: 'Drinking', Resting: 'Resting', ReturningHome: 'Returning home', FollowingFamily: 'Following family', Dead: 'Deceased',
  Experimenting: 'Testing a prototype', Crafting: 'Making a tool',
};
const intentions = {
  Arrived: 'Getting oriented', ExploreNew: 'Exploring unfamiliar ground', ExploreFamiliar: 'Exploring familiar ground',
  LookForFood: 'Searching for a food patch', LookForWater: 'Searching for a spring', NearbyFood: 'Heading to a nearby food patch',
  NearbyWater: 'Heading to a nearby spring', RecallFood: 'Returning to a remembered food patch',
  RecallWater: 'Returning to a remembered spring', Eat: 'Eating at a food patch', Drink: 'Drinking at a spring',
  Rest: 'Resting to recover energy', GoHome: 'Returning to the household', FollowParent: 'Following a parent', Dead: 'Deceased',
  Experiment: 'Comparing a prototype with the ordinary method', Craft: 'Making a tool from a known design',
};
const experiences = {
  Arrived: 'Arrived on the island', MemoryStarted: 'Began recording memories',
  DiscoveredFood: 'Found a food patch', Ate: 'Ate at a known food patch',
  FoundFoodEmpty: 'Found an empty food patch', DiscoveredSpring: 'Discovered a spring', Drank: 'Drank at a known spring',
  Rested: 'Stopped to rest when tired',
  Born: 'Born into a household', LearnedFoodSite: 'Learned where to find a food patch', LearnedSpring: 'Learned where to find a spring',
};
const controls = ['play', 'step', 'speed', 'seed', 'restart', 'agent'];
let map;
let state;
let layout;
let selected = '';
let layer = 'terrain';
let running = false;
let busy = false;
let timer;
let inspector = 'needs';
let memory;
let memoryRequest = 0;
let highlighted = null;
let socialProfile;
let socialRequest = 0;
let homePinned = false;
let craftProfile;
let craftRequest = 0;
let selectedDesign;
let culturePin = null;
const childColor = '#f3a998';
const homeColor = '#f2e5bc';
let islandView;
let mode = 'map';
let followId = null;

async function start3D() {
  try {
    const {IslandView} = await import('/island3d.js');
    islandView = new IslandView(byId('island3d'), byId('agent-tag'), byId('compass-arrow'), id => selectAgent(String(id)), id => {
      selectAgent(String(id));
      followId = id;
      islandView.follow(id);
      drawMap();
      if (matchMedia('(max-width:680px)').matches) byId('map-stage').scrollIntoView({block:'center'});
    });
    setView(document.querySelector('[name="view-mode"]:checked').value);
  } catch (error) {
    console.warn('3D viewer unavailable', error);
    setView('map');
    for(const radio of document.querySelectorAll('[name="view-mode"]:not([value="map"])')) radio.disabled = true;
    byId('view-status').textContent = '3D requires WebGL 2. The map is available.';
  }
}

function setView(next) {
  mode = next !== 'map' && islandView ? next : 'map';
  stopFollowing();
  const three = mode !== 'map';
  byId('roster').hidden = !three;
  if (three) islandView.projection(mode==='iso');
  document.querySelector(`[name="view-mode"][value="${mode}"]`).checked = true;
  canvas.hidden = three;
  byId('island3d').hidden = !three;
  byId('camera-controls').hidden = !three;
  if (!three) byId('agent-tag').hidden = true;
  canvas.parentElement.querySelector('.scale').hidden = three;
  byId('view-status').textContent = three ? (matchMedia('(pointer: coarse)').matches ? 'Drag to orbit. Pinch to zoom.' : 'Drag to orbit. Scroll to zoom.') : '';
  if (!three) byId('compass-arrow').style.transform = '';
  islandView?.setVisible(three);
  updateLegend();
  drawMap();
}

function draw3D() {
  const agent = state.agents[selected];
  const family = new Set();
  const locations = {pin: culturePin === null ? [] : [culturePin], spring: [], food: []};
  if (agent && inspector === 'mind') {
    for (const place of memory?.places ?? []) locations[place.resource === 'Water' ? 'spring' : 'food'].push(place.position);
    if (agent.decision.destination !== null) locations.pin.push(agent.decision.destination);
    if (highlighted !== null) locations.pin.push(highlighted);
  }
  if (agent && inspector === 'society') {
    for (const entry of [socialProfile?.household, socialProfile?.natal_family]) if (entry) {
      for (const id of [...entry.parents, ...entry.children]) family.add(id);
    }
    const home = socialProfile?.household ?? socialProfile?.natal_family;
    if (homePinned && home) locations.pin.push(home.home);
  }
  const id = agent?.activity === 'Dead' ? undefined : agent?.id;
  if (followId !== id && followId !== null) stopFollowing();
  const button = byId('follow');
  button.disabled = id === undefined;
  button.setAttribute('aria-pressed', String(followId !== null));
  button.textContent = followId !== null ? 'Stop following' : 'Follow';
  islandView.update({map, state, selected: id, family, locations, layer});
}

function stopFollowing() {
  followId = null;
  islandView?.follow(null);
}

async function request(path, method = 'GET') {
  const response = await fetch(path, { method, headers: method === 'POST' ? { 'X-Genesis-Control': '1' } : {} });
  if (!response.ok) throw new Error(await response.text());
  return response.json();
}

function buildTerrain() {
  const pixels = 9;
  backdrop.width = backdrop.height = map.width * pixels;
  for (const [i, tile] of map.tiles.entries()) {
    const x = i % map.width;
    const y = Math.floor(i / map.width);
    const [r, g, b] = colors[tile.biome];
    const grain = ((i * 8191 % 59) / 59 - 0.5) * 11;
    const left = map.tiles[x ? i - 1 : i];
    const above = map.tiles[y ? i - map.width : i];
    const light = tile.biome === 'Ocean'
      ? Math.max(-13, tile.elevation * 24) + (Math.abs(tile.elevation * 76 % 10) < 1.7 ? 4 : 0)
      : (tile.elevation - left.elevation + tile.elevation - above.elevation) * 105 + tile.elevation * 10;
    base.fillStyle = `rgb(${r + grain + light}, ${g + grain + light}, ${b + grain + light})`;
    base.fillRect(x * pixels, y * pixels, pixels, pixels);
    if (tile.biome === 'Forest' && tile.timber) {
      base.fillStyle = '#213f3c75';
      base.beginPath();
      base.ellipse(x * pixels + 4.5, y * pixels + 4.5, 2.6, 2, -0.6, 0, Math.PI * 2);
      base.fill();
    }
  }
}

function position(index) {
  return [layout.x + (index % map.width + .5) * layout.cell,
    layout.y + (Math.floor(index / map.width) + .5) * layout.cell];
}

function dot(x, y, size, fill, stroke) {
  ctx.beginPath();
  ctx.arc(x, y, size, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1;
    ctx.stroke();
  }
}

function drawMap() {
  if (!map || !state) return;
  if (mode !== 'map' && islandView) { draw3D(); return; }
  const { width, height } = canvas.getBoundingClientRect();
  if (!width || !height) return;
  const dpr = window.devicePixelRatio || 1;
  const realWidth = Math.round(width * dpr);
  const realHeight = Math.round(height * dpr);
  if (canvas.width !== realWidth || canvas.height !== realHeight) {
    canvas.width = realWidth;
    canvas.height = realHeight;
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const size = Math.min(width * .98, height * .96);
  layout = { x: (width - size) / 2, y: (height - size) / 2, cell: size / map.width };
  byId('scale-bar').style.width = `${Math.round(layout.cell * 100 / map.meters_per_cell)}px`;
  ctx.fillStyle = '#143539';
  ctx.fillRect(0, 0, width, height);
  ctx.drawImage(backdrop, layout.x, layout.y, size, size);

  // Feather the square terrain raster into the surrounding water.
  for (const edge of ['left', 'right', 'top', 'bottom']) {
    const horizontal = edge === 'left' || edge === 'right';
    const start = edge === 'left' ? layout.x : edge === 'right' ? layout.x + size
      : edge === 'top' ? layout.y : layout.y + size;
    const fade = Math.max(12, size * .047) * (edge === 'left' || edge === 'top' ? 1 : -1);
    const gradient = horizontal ? ctx.createLinearGradient(start, 0, start + fade, 0)
      : ctx.createLinearGradient(0, start, 0, start + fade);
    gradient.addColorStop(0, '#143539');
    gradient.addColorStop(1, '#14353900');
    ctx.fillStyle = gradient;
    if (horizontal) ctx.fillRect(start, layout.y, fade, size);
    else ctx.fillRect(layout.x, start, size, fade);
  }

  const night = .35 * (1 - Math.min(1, state.conditions.daylight * 1.65));
  const weatherTint = { Clear: 0, Overcast: .02, Rain: .07, Storm: .14 }[state.conditions.weather];
  ctx.fillStyle = `rgba(11, 29, 50, ${night + weatherTint})`;
  ctx.fillRect(0, 0, width, height);

  for (const [i, tile] of map.tiles.entries()) {
    if (!tile.spring && layer !== 'resources') continue;
    if (!tile.spring && !tile.timber && !tile.stone && state.food[i] < 1) continue;
    const [x, y] = position(i);
    if (tile.spring) {
      dot(x, y, 3, springColor, '#143d4a');
    } else if (state.food[i] >= 1) {
      dot(x, y, 1.75, resourceColors.food);
    } else if (tile.timber || tile.stone) {
      ctx.fillStyle = tile.timber ? resourceColors.timber : resourceColors.stone;
      ctx.fillRect(x - 1, y - 1, 2, 2);
    }
  }
  if (layer === 'homes') {
    for (const home of new Set(state.society.homes)) drawHome(home, 6);
  }
  if (culturePin !== null) {
    const [x, y] = position(culturePin);
    dot(x, y, 8, '#825820b0', '#ffe3a3');
    dot(x, y, 2.5, '#ffe3a3');
  }
  for (const agent of state.agents) {
    if (agent.activity === 'Dead' || String(agent.id) === selected) continue;
    const child = ageOf(agent) < 18;
    dot(...position(agent.position), child ? 2.65 : 3.75, child ? childColor : personColor, '#372a22');
  }
  const inspected = state.agents[selected];
  if (inspected) {
    if (inspector === 'mind') {
      for (const place of memory?.places ?? []) {
        dot(...position(place.position), 2.8, place.resource === 'Water' ? springColor : resourceColors.food, '#f5f1d9');
      }
      const target = inspected.decision.destination;
      if (target !== null) dot(...position(target), 6.5, '#173b4250', '#f6f0cc');
      if (highlighted !== null) dot(...position(highlighted), 9, '#a4693e70', '#ffcc8a');
    }
    if (inspector === 'society' && socialProfile) {
      const family = socialProfile.household ?? socialProfile.natal_family;
      if (family && homePinned) drawHome(family.home, 8);
      const relatives = new Set([
        ...(socialProfile.household?.parents ?? []), ...(socialProfile.household?.children ?? []),
        ...(socialProfile.natal_family?.parents ?? []), ...(socialProfile.natal_family?.children ?? []),
      ]);
      relatives.delete(inspected.id);
      for (const id of relatives) {
        const relative = state.agents[id];
        if (relative && relative.activity !== 'Dead') dot(...position(relative.position), 5.5, '#d9918a55', '#f5b7ab');
      }
    }
    const [x, y] = position(inspected.position);
    dot(x, y, 10, '#182d2899', '#fff1cc');
    dot(x, y, 4.1, inspected.activity === 'Dead' ? '#b9a8aa' : personColor);
    ctx.font = 'bold 12px system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.lineWidth = 3;
    ctx.strokeStyle = '#162c2b';
    ctx.strokeText(inspected.name, x, y - 14);
    ctx.fillStyle = '#fff2d6';
    ctx.fillText(inspected.name, x, y - 14);
  }
}

function drawHome(tile, radius) {
  const [x, y] = position(tile);
  dot(x, y, radius, '#173b42', homeColor);
  ctx.fillStyle = homeColor;
  ctx.fillRect(x - 2, y - 2, 4, 4);
}

function updateLegend() {
  const primary = layer === 'terrain'
    ? ['Beach', 'Meadow', 'Forest', 'Highland'].map(name => [name, `rgb(${colors[name].join(',')})`])
    : layer === 'homes' ? [['Household', homeColor]] : [['Food', resourceColors.food], ['Timber', resourceColors.timber], ['Stone', resourceColors.stone]];
  const people = mode === 'map' ? [['Adult', personColor], ['Child', childColor]] : [];
  byId('legend').replaceChildren(...[...primary, ['Spring', springColor], ...people].map(([name, color]) => {
    const label = document.createElement('span');
    const swatch = document.createElement('i');
    swatch.style.setProperty('--swatch', color);
    label.append(swatch, name);
    return label;
  }));
}

const pad = n => String(n).padStart(2, '0');
const clock = minute => `${pad(Math.floor(minute / 60))}:${pad(minute % 60)}`;
const percent = value => `${Math.round(value * 100)}%`;
function ageOf(agent) {
  const life = agent.life;
  return life.starting_age + Math.floor(((life.died_at ?? state.tick) - life.born_at) / state.society.ticks_per_age_year);
}

function dateAt(tick) {
  const elapsed = 360 + tick * 10;
  return `D${Math.floor(elapsed / 1440) + 1} ${clock(elapsed % 1440)}`;
}

function renderInspector() {
  const agent = state.agents[selected];
  const details = byId('agent-details');
  byId('filter').disabled = !agent;
  byId('inspector-tabs').hidden = !agent;
  byId('agent-mind').hidden = !agent || inspector !== 'mind';
  byId('agent-society').hidden = !agent || inspector !== 'society';
  byId('agent-craft').hidden = !agent || inspector !== 'craft';
  details.hidden = Boolean(agent) && inspector !== 'needs';
  if (!agent) {
    details.textContent = 'Select a map marker or use the list to see an inhabitant’s needs, memories, and family.';
    byId('filter').checked = false;
    return;
  }
  if (inspector === 'mind') {
    renderMind(agent);
    return;
  }
  if (inspector === 'society') {
    renderSocialProfile(agent);
    return;
  }
  if (inspector === 'craft') {
    renderCraft();
    return;
  }
  const activity = document.createElement('p');
  activity.className = 'activity';
  activity.textContent = activities[agent.activity];
  const meters = document.createElement('dl');
  meters.className = 'meters';
  for (const [label, key] of [['Hunger', 'hunger'], ['Thirst', 'thirst'], ['Fatigue', 'fatigue'], ['Health', 'health']]) {
    const term = document.createElement('dt');
    term.textContent = label;
    const gauge = document.createElement('dd');
    const meter = document.createElement('meter');
    meter.max = 1;
    meter.value = agent[key];
    meter.optimum = key === 'health' ? 1 : 0;
    meter.low = .35;
    meter.high = .75;
    meter.setAttribute('aria-label', label);
    gauge.append(meter);
    const value = document.createElement('dd');
    value.className = 'value';
    value.textContent = percent(agent[key]);
    meters.append(term, gauge, value);
  }
  const stats = document.createElement('p');
  stats.textContent = `${(agent.distance_m / 1000).toFixed(2)} km walked · ${agent.meals} meals · ${agent.drinks} drinks`;
  details.replaceChildren(activity, meters, stats);
}

byId('contact').addEventListener('submit', async event => {
  event.preventDefault();
  if (busy || selected === '') return;
  const word = event.target.querySelector('input').value.toLowerCase();
  busy = true;
  try {
    await receive(await request('/api/say/' + selected + '/' + word, 'POST'));
  } catch (error) { report(error); }
  finally { busy = false; if (running) schedule(); }
});

function renderMind(agent) {
  const { pairs, mutations } = agent.genome;
  const trait = i => percent((pairs[i][0] + pairs[i][1]) / 2);
  byId('genes').textContent = 'Energy efficiency ' + trait(3) + ' | Endurance ' + trait(4) + ' | Mutations ' + mutations;
  const speech = agent.speech;
  const vocabulary = speech.words.map((word, i) => word && (word + ' (' + ['food', 'water', 'craft'][i] + (speech.evidence[i] < 2 ? ', learning)' : ')'))).filter(Boolean);
  byId('words').textContent = vocabulary.length ? vocabulary.join(' | ') + ' | Understood ' + speech.understood + ' times' : 'No words yet. Neighbors learn through repeated demonstrations.';
  byId('contact').hidden = agent.activity === 'Dead';
  byId('reply').textContent = speech.reply;
  byId('decision').textContent = intentions[agent.decision.intent];
  byId('personality').replaceChildren(...Object.entries(agent.personality).map(([key, value]) => {
    const trait = document.createElement('div');
    const term = document.createElement('dt');
    const level = document.createElement('dd');
    term.textContent = key[0].toUpperCase() + key.slice(1);
    level.textContent = percent(value);
    trait.append(term, level);
    return trait;
  }));
  byId('learning').textContent = `Curiosity now ${percent(agent.curiosity)} · Frustration ${percent(agent.frustration)}\n` +
    `${agent.visited_cells} cells explored · ${agent.successful_returns} successful returns from ${agent.recall_trips} memory-guided trips · ${agent.empty_patches} empty patches found`;
}

function updateMemoryList(id, records, fallback) {
  const list = byId(id);
  const signature = JSON.stringify([records, fallback]);
  if (list.dataset.signature === signature) return;
  list.dataset.signature = signature;
  const previousFocus = list.contains(document.activeElement) ? document.activeElement.dataset.key : null;
  const items = records.map(({ label, meta, tile, key }) => {
    const item = document.createElement('li');
    const button = document.createElement('button');
    button.type = 'button';
    button.dataset.tile = tile;
    button.dataset.key = key;
    button.setAttribute('aria-pressed', String(highlighted === tile));
    const detail = document.createElement('span');
    detail.className = 'meta';
    detail.textContent = meta;
    button.append(label, detail);
    button.addEventListener('click', () => {
      highlighted = highlighted === tile ? null : tile;
      for (const marker of document.querySelectorAll('.memory-list button')) {
        marker.setAttribute('aria-pressed', String(Number(marker.dataset.tile) === highlighted));
      }
      drawMap();
    });
    item.append(button);
    return item;
  });
  if (!items.length) {
    const empty = document.createElement('li');
    empty.className = 'empty';
    empty.textContent = fallback;
    items.push(empty);
  }
  list.replaceChildren(...items);
  if (previousFocus) Array.from(list.querySelectorAll('button')).find(button => button.dataset.key === previousFocus)?.focus({preventScroll: true});
}

function renderMemory(fallback = 'Loading experiences…') {
  const episodes = (memory?.episodes ?? []).map(episode => ({
    label: experiences[episode.kind], tile: episode.position, key: `${episode.tick}-${episode.kind}-${episode.position}`,
    meta: [dateAt(episode.tick), episode.from_recall ? 'From memory' : '',
      episode.source_agent === undefined ? '' : `Taught by ${state.agents[episode.source_agent]?.name ?? 'another inhabitant'}`,
      episode.expectation === null ? '' : `${percent(episode.expectation)} expected reliability`].filter(Boolean).join(' · '),
  }));
  const places = [...(memory?.places ?? [])].sort((a, b) => b.last_seen - a.last_seen).map(place => ({
    label: place.resource === 'Water' ? 'Freshwater spring' : 'Food patch', tile: place.position,
    key: `${place.resource}-${place.position}`,
    meta: [`${percent(place.reliability)} reliable`, `${place.successes} successful`,
      place.learned_from === undefined ? '' : `Learned from ${state.agents[place.learned_from]?.name ?? 'another inhabitant'}`,
      place.misses ? `${place.misses} empty` : '', place.retry_after > memory.tick ? `Retry after ${dateAt(place.retry_after)}` : ''].filter(Boolean).join(' · '),
  }));
  byId('places-heading').textContent = `Remembered places${memory ? ` (${places.length})` : ''}`;
  byId('food-outlook').textContent = memory ? `Learned food outlook this season. Forest ${percent(memory.food_outlook.forest)} · Meadow ${percent(memory.food_outlook.meadow)}` : '';
  updateMemoryList('memories', episodes, memory ? 'No experiences recorded yet.' : fallback);
  updateMemoryList('places', places, memory ? 'No food patches or springs learned yet.' : fallback);
}

function renderSociety() {
  const data = state.society;
  byId('generations').textContent = `${data.generations} ${data.generations === 1 ? 'generation' : 'generations'}`;
  const stats = byId('census-stats');
  const numbers = [['Living', state.population], ['Children', data.children], ['Households', data.households],
    ['Births', data.births], ['Deaths', data.deaths], ['Lessons shared', data.lessons]];
  stats.replaceChildren(...numbers.map(([label, count]) => {
    const group = document.createElement('div');
    const term = document.createElement('dt');
    const value = document.createElement('dd');
    term.textContent = label;
    value.textContent = count;
    group.append(term, value);
    return group;
  }));
  byId('social-totals').textContent = `${data.gifts} food or water gifts · ${data.family_lessons} lessons within families`;
  const census = [...data.census.slice(-39), {tick: state.tick, alive: state.population}];
  if (census.length > 1 && census.at(-1).tick === census.at(-2).tick) census.pop();
  const chart = byId('census-chart');
  chart.hidden = census.length < 2;
  if (chart.hidden) return;
  const max = Math.max(1, ...census.map(sample => sample.alive));
  chart.setAttribute('aria-label', `Population history from ${dateAt(census[0].tick)} to ${dateAt(census.at(-1).tick)}. ` +
    `${census[0].alive} at the start and ${census.at(-1).alive} now.`);
  chart.replaceChildren(...census.map(sample => {
    const bar = document.createElement('span');
    bar.style.setProperty('--column', `${Math.max(3, 100 * sample.alive / max)}%`);
    bar.title = `${dateAt(sample.tick)} · ${sample.alive} living`;
    return bar;
  }));
}

function personButton(id, label) {
  const person = state.agents[id];
  const button = document.createElement('button');
  button.type = 'button';
  button.dataset.person = id;
  button.textContent = label ?? `${person.name}${person.activity === 'Dead' ? ' (deceased)' : ''}`;
  button.addEventListener('click', () => selectAgent(String(id)));
  return button;
}

function renderSocialProfile(agent, fallback = 'Loading relationships…') {
  const age = ageOf(agent);
  const stage = agent.activity === 'Dead' ? 'Deceased' : age < 1 ? 'Infant' : age < 18 ? 'Child' : age >= 63 ? 'Elder' : 'Adult';
  byId('life-stage').textContent = `${stage} · Age ${age} · Generation ${agent.life.generation + 1}`;
  byId('life-contributions').textContent = `${agent.life.gifts_given} gifts given · ${agent.life.gifts_received} received · ` +
    `${agent.life.lessons_given} lessons taught · ${agent.life.lessons_received} learned`;
  const list = byId('family');
  const relationships = byId('relationships');
  const pin = byId('home-pin');
  if (!socialProfile) {
    list.textContent = fallback;
    list.dataset.signature = '';
    relationships.replaceChildren();
    relationships.dataset.signature = '';
    pin.hidden = true;
    return;
  }
  const {household, natal_family: natal} = socialProfile;
  pin.hidden = !household && !natal;
  pin.setAttribute('aria-pressed', String(homePinned));
  pin.textContent = homePinned ? 'Hide home' : 'Show home';
  const family = [['Partner', household?.parents.filter(id => id !== agent.id)],
    ['Parents', natal?.parents], ['Children', household?.children], ['Siblings', natal?.children.filter(id => id !== agent.id)]];
  const signature = JSON.stringify(family.map(([label, ids]) => [label, ids?.map(id => [id, state.agents[id].activity === 'Dead'])]));
  if (list.dataset.signature !== signature) {
    list.dataset.signature = signature;
    const rows = family.filter(([, ids]) => ids?.length).flatMap(([label, ids]) => {
      const term = document.createElement('dt');
      const value = document.createElement('dd');
      term.textContent = label;
      value.append(...ids.map(id => personButton(id)));
      return [term, value];
    });
    if (!rows.length) {
      const empty = document.createElement('dd');
      empty.textContent = 'No recorded family yet.';
      rows.push(empty);
    }
    list.replaceChildren(...rows);
  }
  const bonds = socialProfile.relationships;
  const key = JSON.stringify(bonds.map(({id, bond, friend}) => [id, percent(bond.trust), bond.meetings, bond.shared, bond.lessons, friend, state.agents[id].activity === 'Dead']));
  if (relationships.dataset.signature === key) return;
  relationships.dataset.signature = key;
  const focused = relationships.contains(document.activeElement) ? document.activeElement.dataset.person : null;
  relationships.replaceChildren(...bonds.map(({id, bond, friend}) => {
    const item = document.createElement('li');
    const button = personButton(id);
    const meta = document.createElement('span');
    meta.className = 'meta';
    meta.textContent = `${friend ? 'Trusted' : 'Acquaintance'} · ${percent(bond.trust)} trust · ${bond.meetings} meetings · ${bond.shared} gifts · ${bond.lessons} lessons`;
    button.append(meta);
    item.append(button);
    return item;
  }));
  if (!bonds.length) {
    const empty = document.createElement('li');
    empty.className = 'empty';
    empty.textContent = 'No encounters recorded yet.';
    relationships.append(empty);
  } else if (focused) {
    relationships.querySelector(`[data-person="${focused}"]`)?.focus({preventScroll: true});
  }
}

async function refreshSociety() {
  if (inspector !== 'society' || selected === '') return;
  const serial = ++socialRequest;
  try {
    const result = await request(`/api/society/${selected}`);
    if (serial !== socialRequest || inspector !== 'society' || String(result.agent_id) !== selected || result.seed !== state.seed) return;
    socialProfile = result;
    renderSocialProfile(state.agents[selected]);
    drawMap();
  } catch {
    if (serial === socialRequest && !socialProfile) renderSocialProfile(state.agents[selected], 'Could not load relationships. Reopen this panel to retry.');
  }
}

const taskNames = {Food: 'Food preparation', Water: 'Water carrying', Rest: 'Rest'};
const designKey = design => `${design.task}/${design.material}/${design.form}`;
const designName = design => `${design.material} ${design.form.toLowerCase()}`;
const gainText = gain => `${gain >= 0 ? '+' : '−'}${percent(Math.abs(gain))}`;
const nameOf = id => state.agents[id]?.name ?? 'Unknown inhabitant';

function note(label, meta, action) {
  const row = document.createElement('li');
  const caption = document.createElement(action ? 'button' : 'span');
  caption.textContent = label;
  if (action) {
    caption.type = 'button';
    caption.addEventListener('click', action);
  }
  const detail = document.createElement('span');
  detail.className = 'meta';
  detail.textContent = meta;
  if (action) caption.append(detail);
  else row.append(detail);
  row.prepend(caption);
  return row;
}

function updateRows(id, data, build, fallback) {
  const list = byId(id);
  const key = JSON.stringify([data, fallback]);
  if (key === list.dataset.signature) return;
  list.dataset.signature = key;
  const items = data.map(build);
  if (!items.length) {
    const empty = document.createElement('li');
    empty.className = 'empty';
    empty.textContent = fallback;
    items.push(empty);
  }
  list.replaceChildren(...items);
}

function showDesign(design, jump = false) {
  selectedDesign = designKey(design);
  culturePin = null;
  renderCulture();
  drawMap();
  if (jump) byId('discoveries').focus();
}

function renderDiscoveryDetail(record) {
  const node = byId('design-detail');
  const signature = JSON.stringify([record, culturePin]);
  if (signature === node.dataset.signature) return;
  node.dataset.signature = signature;
  if (!record) {
    node.textContent = 'Inhabitants test local materials and compare each prototype with their usual method.';
    return;
  }
  const {design, refines} = record;
  const heading = document.createElement('h3');
  heading.textContent = designName(design);
  const subtitle = document.createElement('p');
  subtitle.className = 'meta';
  subtitle.textContent = `${taskNames[design.task]} · ${gainText(record.measured_gain)} in the inventor’s trials · ${dateAt(record.tick)}`;
  const facts = document.createElement('dl');
  facts.className = 'family';
  const add = (label, value) => {
    const term = document.createElement('dt');
    term.textContent = label;
    const detail = document.createElement('dd');
    detail.append(value);
    facts.append(term, detail);
  };
  add('Inventor', personButton(record.inventor));
  add('Generations', `${record.generation + 1} → ${record.highest_generation + 1}`);
  add('Adoption', `${record.living_holders} living holders · ${record.equipped} equipped`);
  add('Evidence', `${record.independent_validations} independent ${record.independent_validations === 1 ? 'validation' : 'validations'}`);
  add('Teaching', `${record.lessons} lessons · ${record.intergenerational_lessons} passed to younger generations`);
  if (refines) {
    const parent = document.createElement('button');
    parent.type = 'button';
    parent.textContent = designName(refines);
    parent.addEventListener('click', () => showDesign(refines));
    add('Refines', parent);
  }
  const actions = document.createElement('div');
  actions.className = 'design-actions';
  const pin = document.createElement('button');
  pin.type = 'button';
  pin.textContent = culturePin === record.position ? 'Clear discovery site' : 'Show discovery site';
  pin.addEventListener('click', () => {
    culturePin = culturePin === record.position ? null : record.position;
    renderDiscoveryDetail(record);
    drawMap();
    if (culturePin !== null) {
      stopFollowing();
      if (mode !== 'map') islandView.locate(culturePin);
      drawMap();
      byId('map-stage').scrollIntoView({block: 'center'});
    }
  });
  actions.append(pin);
  node.replaceChildren(heading, subtitle, facts, actions);
}

function renderCulture() {
  const culture = state.culture;
  byId('culture-jump').textContent = `Discoveries (${culture.designs.length})`;
  byId('culture-totals').textContent = `${culture.trials} trials · ${culture.tools_made} tools made · ${culture.intergenerational_lessons} lessons across generations`;
  if (!selectedDesign && culture.designs.length) selectedDesign = designKey(culture.designs.at(-1).design);
  const catalog = [...culture.designs].reverse().map(record => ({...record, selected: designKey(record.design) === selectedDesign}));
  updateRows('designs', catalog, record => {
    const row = note(designName(record.design), `${taskNames[record.design.task]} · ${record.living_holders} living holders${record.refines ? ' · Refinement' : ''}`,
      () => showDesign(record.design));
    row.querySelector('button').setAttribute('aria-pressed', String(record.selected));
    return row;
  }, 'No design has passed three trials yet.');
  renderDiscoveryDetail(catalog.find(record => record.selected));
  renderWorkLog();
}

function renderWorkLog() {
  const kind = byId('work-kind').value;
  const culture = state.culture;
  let records = culture.events;
  if (kind === 'teaching' || kind === 'next-generation') {
    records = kind === 'teaching' ? culture.teaching : culture.inheritance;
  } else if (kind === 'trials') {
    records = records.filter(entry => entry.measured_gain !== null);
  } else if (kind === 'crafting') {
    records = records.filter(entry => entry.kind === 'crafted');
  } else {
    records = [...culture.designs].reverse().map(record => ({...record, actor: record.inventor, kind: record.refines ? 'refined' : 'invented'}));
  }
  updateRows('work-events', records.slice(0, 35), entry => {
    const {kind, design} = entry;
    const names = {trial: 'tested', rejected: 'set aside', invented: 'validated', refined: 'refined', replicated: 'independently validated'};
    const label = kind === 'taught' ? `${nameOf(entry.actor)} taught ${nameOf(entry.learner)} to make a ${designName(design).toLowerCase()}`
      : `${nameOf(entry.actor)} ${names[kind] ?? 'made'} a ${designName(design).toLowerCase()}`;
    const result = kind === 'taught' ? `Generation ${entry.generation + 1} → ${entry.learner_generation + 1}`
      : kind === 'crafted' ? 'Made from a known design' : gainText(entry.measured_gain);
    const known = culture.designs.some(record => designKey(record.design) === designKey(design));
    return note(label, `${dateAt(entry.tick)} · ${taskNames[design.task]} · ${result}`,
      known ? () => showDesign(design) : () => selectAgent(String(entry.actor)));
  }, kind === 'next-generation' ? 'No design has been taught to a younger generation yet.' : 'No entries yet. Run the island to see new activity.');
}

function renderCraft(fallback = 'Loading craft records…') {
  const workshop = craftProfile?.workshop;
  byId('craft-counts').textContent = workshop ? `${workshop.tools_made} tools made · ${workshop.tool_uses} uses` : '';
  updateRows('tools', (workshop?.tools ?? []).filter(Boolean), tool => note(designName(tool.design),
    `${taskNames[tool.design.task]} · ${tool.uses_left} uses left`, () => showDesign(tool.design, true)), workshop ? 'No tools carried.' : fallback);
  updateRows('recipes', [...(workshop?.recipes ?? [])].reverse(), recipe => {
    const who = recipe.learned_from;
    const row = note(`${designName(recipe.design)} · ${taskNames[recipe.design.task]}`,
      `${gainText(recipe.measured_gain)} measured gain · ${dateAt(recipe.learned_at)} · ${who === null ? 'Personally validated' : `Taught by ${nameOf(who)}`}`);
    if (who !== null) row.append(personButton(who, `Inspect ${nameOf(who)}`));
    return row;
  }, workshop ? 'No validated or taught designs yet.' : fallback);
  const trials = [...(workshop?.trials ?? [])].sort((a, b) => b.last_tick - a.last_tick);
  updateRows('personal-trials', trials, trial => {
    const learned = workshop.recipes.find(recipe => designKey(recipe.design) === designKey(trial.design));
    const outcome = learned ? (learned.learned_from === null ? 'Validated' : 'Taught') : trial.samples === 3 ? 'Set aside' : 'Testing';
    return note(`${designName(trial.design)} · ${taskNames[trial.design.task]}`, `${trial.samples}/3 trials · ${gainText(trial.mean_gain)} mean · ${outcome}`);
  }, workshop ? 'No trials run yet.' : fallback);
}

async function refreshCraft() {
  if (inspector !== 'craft' || selected === '') return;
  const serial = ++craftRequest;
  try {
    const result = await request(`/api/craft/${selected}`);
    if (serial !== craftRequest || inspector !== 'craft' || String(result.agent_id) !== selected || result.seed !== state.seed) return;
    craftProfile = result;
    renderCraft();
  } catch {
    if (serial === craftRequest && !craftProfile) renderCraft('Could not load craft records. Reopen this panel to retry.');
  }
}

async function refreshMemory() {
  if (inspector !== 'mind' || selected === '') return;
  const serial = ++memoryRequest;
  try {
    const result = await request(`/api/memory/${selected}`);
    if (serial !== memoryRequest || inspector !== 'mind' || String(result.agent_id) !== selected || result.seed !== state.seed) return;
    memory = result;
    renderMemory();
    drawMap();
  } catch {
    if (serial === memoryRequest && !memory) renderMemory('Could not load memories. Reopen this panel to retry.');
  }
}

function renderEvents() {
  const list = byId('events');
  const category = byId('log-kind').value;
  const source = category === 'social' ? state.society.events : category === 'milestones' ? state.society.milestones : state.events;
  const events = byId('filter').checked ? source.filter(event => event.people ? event.people.includes(Number(selected)) : String(event.agent_id) === selected) : source;
  const key = JSON.stringify([events, byId('filter').checked]);
  if (key === list.dataset.signature) return;
  list.dataset.signature = key;
  const items = events.map(event => {
    const elapsed = 360 + event.tick * 10;
    const item = document.createElement('li');
    const time = document.createElement('time');
    time.textContent = dateAt(event.tick);
    time.setAttribute('aria-label', `Day ${Math.floor(elapsed / 1440) + 1}, ${clock(elapsed % 1440)}`);
    const subject = event.people?.[0] ?? event.agent_id;
    if (subject !== null && subject !== undefined && state.agents[subject]) {
      const link = personButton(subject, event.message);
      link.className = 'event-person';
      item.append(time, link);
    } else {
      item.append(time, event.message);
    }
    return item;
  });
  if (!items.length) {
    const empty = document.createElement('li');
    empty.className = 'empty';
    empty.textContent = byId('filter').checked ? 'No recent events for this inhabitant.' : 'No events recorded yet.';
    items.push(empty);
  }
  list.replaceChildren(...items);
}

function render() {
  const { minute, day, weather, season, temperature_c: temp } = state.conditions;
  byId('time').textContent = clock(minute);
  byId('day').textContent = `Day ${day}`;
  byId('season').textContent = season;
  byId('weather').textContent = weather;
  byId('temp').textContent = `${Math.round(temp)} °C`;
  byId('population').textContent = `${state.population} alive`;
  renderSociety();
  renderCulture();
  renderInspector();
  renderEvents();
  drawMap();
  refreshMemory();
  refreshSociety();
  refreshCraft();
}

async function receive(snapshot, reset = false) {
  if (!map || map.seed !== snapshot.seed) {
    map = await request('/api/map');
    if (map.seed !== snapshot.seed) throw new Error('World changed in another tab');
    buildTerrain();
  }
  if (!state || reset || state.seed !== snapshot.seed || snapshot.tick < state.tick) {
    stopFollowing();
    selected = '';
    memory = undefined;
    memoryRequest += 1;
    socialProfile = undefined;
    socialRequest += 1;
    craftProfile = undefined;
    craftRequest += 1;
    selectedDesign = undefined;
    culturePin = null;
    homePinned = false;
    highlighted = null;
    byId('seed').value = snapshot.seed;
  }
  const picker = byId('agent');
  const key = JSON.stringify(snapshot.agents.map(agent => [agent.name, agent.activity === 'Dead']));
  if (picker.dataset.signature !== key) {
    picker.dataset.signature = key;
    const living = document.createElement('optgroup');
    const deceased = document.createElement('optgroup');
    living.label = 'Living';
    deceased.label = 'Deceased';
    for (const agent of snapshot.agents) {
      (agent.activity === 'Dead' ? deceased : living).append(new Option(agent.name, agent.id));
    }
    picker.replaceChildren(new Option('Inspect an inhabitant', ''), living);
    if (deceased.children.length) picker.append(deceased);
  }
  picker.value = selected;
  state = snapshot;
  render();
}

function setRunning(value) {
  running = value;
  clearTimeout(timer);
  byId('play').innerHTML = value ? '<span aria-hidden="true">Ⅱ</span> Pause' : '<span aria-hidden="true">▶</span> Run';
  byId('play').setAttribute('aria-pressed', String(value));
  const status = byId('status');
  status.classList.remove('error');
  status.textContent = value ? 'Running' : 'Paused';
}

function report(error) {
  setRunning(false);
  byId('status').classList.add('error');
  byId('status').textContent = `${error.message}. Check the local server and reload.`;
}

async function advance(ticks) {
  if (busy) return;
  busy = true;
  try {
    await receive(await request(`/api/step/${ticks}`, 'POST'));
  } catch (error) {
    report(error);
  } finally {
    busy = false;
    if (running) schedule();
  }
}

function schedule() {
  clearTimeout(timer);
  timer = setTimeout(() => advance(Number(byId('speed').value)), 650);
}

function selectAgent(id) {
  if (selected !== id) {
    memory = undefined;
    memoryRequest += 1;
    socialProfile = undefined;
    socialRequest += 1;
    craftProfile = undefined;
    craftRequest += 1;
    homePinned = false;
    highlighted = null;
  }
  selected = id;
  byId('agent').value = id;
  renderInspector();
  renderEvents();
  if (inspector === 'mind') renderMemory();
  drawMap();
  refreshMemory();
  refreshSociety();
  refreshCraft();
}

byId('play').addEventListener('click', () => {
  setRunning(!running);
  if (running) schedule();
});
byId('step').addEventListener('click', () => {
  setRunning(false);
  advance(1);
});
byId('reset-form').addEventListener('submit', async event => {
  event.preventDefault();
  if (busy) return;
  setRunning(false);
  if (state.tick > 0 && !window.confirm('Restart this world and replace its saved memories, families, and discoveries?')) return;
  busy = true;
  try {
    await receive(await request(`/api/reset/${byId('seed').valueAsNumber}`, 'POST'), true);
  } catch (error) {
    report(error);
  } finally {
    busy = false;
    if (running) schedule();
  }
});
byId('agent').addEventListener('change', event => selectAgent(event.target.value));
byId('filter').addEventListener('change', renderEvents);
byId('log-kind').addEventListener('change', renderEvents);
byId('work-kind').addEventListener('change', renderWorkLog);
byId('home-pin').addEventListener('click', () => {
  homePinned = !homePinned;
  renderSocialProfile(state.agents[selected]);
  drawMap();
  const home = socialProfile?.household ?? socialProfile?.natal_family;
  if (homePinned && home && mode !== 'map') {
    stopFollowing();
    islandView.locate(home.home);
    drawMap();
  }
});
for (const radio of document.querySelectorAll('[name="inspector"]')) {
  radio.addEventListener('change', () => {
    inspector = radio.value;
    renderInspector();
    if (inspector === 'mind') renderMemory();
    drawMap();
    refreshMemory();
    refreshSociety();
    refreshCraft();
  });
}
for (const radio of document.querySelectorAll('[name="layer"]')) {
  radio.addEventListener('change', () => { layer = radio.value; updateLegend(); drawMap(); });
}
canvas.addEventListener('click', event => {
  if (!layout) return;
  const rect = canvas.getBoundingClientRect();
  let nearest;
  let radius = 11;
  for (const agent of state.agents) {
    if (agent.activity === 'Dead') continue;
    const [x, y] = position(agent.position);
    const distance = Math.hypot(x - (event.clientX - rect.left), y - (event.clientY - rect.top));
    if (distance < radius) { nearest = agent; radius = distance; }
  }
  if (nearest) selectAgent(String(nearest.id));
});
for (const radio of document.querySelectorAll('[name="view-mode"]')) {
  radio.addEventListener('change', () => setView(radio.value));
}
byId('zoom-in').addEventListener('click', () => islandView?.zoom(.78));
byId('zoom-out').addEventListener('click', () => islandView?.zoom(1.27));
byId('reset-camera').addEventListener('click', () => { stopFollowing(); islandView?.reset(); drawMap(); });
byId('follow').addEventListener('click', () => {
  if (followId !== null) stopFollowing();
  else { followId = state.agents[selected].id; islandView.follow(followId); }
  drawMap();
});
byId('island3d').addEventListener('webglcontextlost', event => {
  event.preventDefault();
  setView('map');
  byId('view-status').textContent = '3D lost its graphics context. Reload to retry.';
});
new ResizeObserver(drawMap).observe(byId('map-stage'));
updateLegend();
start3D();
request('/api/state').then(snapshot => receive(snapshot)).then(() => {
  controls.forEach(id => { byId(id).disabled = false; });
  setRunning(false);
}).catch(report);
