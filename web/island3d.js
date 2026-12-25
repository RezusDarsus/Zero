import * as THREE from 'three';
import { OrbitControls } from '/vendor/OrbitControls.js';

import {GroundCover, buildLandscape, ocean, height, random} from './landscape.js';
import {appearance, createFigures, Portraits} from './people.js';

const markerColors = { adult: '#ffbf68', child: '#f39586', spring: '#51e7ed', food: '#e7ad5e', timber: '#a2e87f', stone: '#e1d9f3', pin: '#ffe2a0' };
export class IslandView {
  constructor(canvas, label, compass, select, visit) {
    this.canvas = canvas;
    this.label = label;
    this.compass = compass;
    this.select = select;
    this.renderer = new THREE.WebGLRenderer({canvas, antialias: true, alpha: false});
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.6));
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.shadowMap.autoUpdate = false;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.19;
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color('#caeaf3');
    this.scene.fog = new THREE.Fog('#caeaf3', 94, 188);
    this.camera = new THREE.PerspectiveCamera(42, 1, .15, 900);
    this.sun = new THREE.DirectionalLight('#fff0d5', 2.2);
    this.sun.position.set(-49, 65, 31);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(1536,1536);
    Object.assign(this.sun.shadow.camera,{left:-39,right:39,top:39,bottom:-39,near:12,far:156});
    this.sun.shadow.camera.updateProjectionMatrix();
    this.sun.shadow.bias = -.00025;
    this.sun.shadow.normalBias = .035;
    this.ambient = new THREE.HemisphereLight('#e2f3ff', '#e4c59a', 1.6);
    this.scene.add(this.sun, this.ambient);
    this.sea = new THREE.Mesh(new THREE.PlaneGeometry(1000, 1000), ocean());
    this.sea.rotation.x = -Math.PI / 2;
    this.scene.add(this.sea);
    this.sea.material.uniforms.horizon.value=this.scene.background;
    this.cover = new GroundCover(this.scene);
    this.land = new THREE.Group();
    this.people = new THREE.Group();
    this.overlays = new THREE.Group();
    this.scene.add(this.land, this.people, this.overlays);
    this.agents = new Map();
    // Fixed-size symbols keep distant people selectable without enlarging their bodies.
    const dots = new THREE.BufferGeometry();
    dots.setAttribute('position',new THREE.BufferAttribute(new Float32Array(96*3),3));
    dots.setAttribute('color',new THREE.BufferAttribute(new Float32Array(96*3),3));
    dots.setDrawRange(0,0);
    this.dots = new THREE.Points(dots,new THREE.ShaderMaterial({
      transparent:true,depthWrite:false,depthTest:false,vertexColors:true,
      uniforms:{size:{value:7*this.renderer.getPixelRatio()}},
      vertexShader:`
        uniform float size;
        varying vec3 tint;
        void main(){
          tint=color;
          gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);
          gl_PointSize=size;
        }`,
      fragmentShader:`
        varying vec3 tint;
        void main(){
          float r=length(gl_PointCoord-.5);
          gl_FragColor=vec4(mix(tint,vec3(.01,.04,.035),smoothstep(.24,.35,r)),1.-smoothstep(.4,.5,r));
          #include <colorspace_fragment>
        }`
    }));
    this.dots.frustumCulled=false;
    this.dots.renderOrder=10;
    this.scene.add(this.dots);
    this.resources = new THREE.Group();
    this.homes = new THREE.Group();
    this.pins = new THREE.Group();
    this.overlays.add(this.resources, this.homes, this.pins);
    this.figures = createFigures(this.people,96);
    this.portraits = new Portraits(this.renderer,visit);
    this.pointer = new THREE.OctahedronGeometry(.24, 0);
    this.ring = new THREE.TorusGeometry(.44, .055, 5, 20).rotateX(-Math.PI / 2);
    this.materials = Object.fromEntries(Object.entries(markerColors).map(([key, color]) => [key, new THREE.MeshBasicMaterial({color})]));
    this.motion = matchMedia('(prefers-reduced-motion: reduce)');
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.enableDamping = !this.motion.matches;
    this.controls.zoomToCursor = true;
    this.controls.maxPolarAngle = Math.PI * .47;
    this.controls.minPolarAngle = .14;
    this.controls.minDistance = .12;
    this.controls.minZoom = .52;
    this.controls.maxZoom = 650;
    this.controls.maxDistance = 205;
    this.controls.maxTargetRadius = 57;
    this.controls.addEventListener('change', () => this.schedule());
    canvas.addEventListener('wheel', () => { this.overview=false; }, {passive:true});
    canvas.addEventListener('pointerdown', event => { this.overview=false; this.press = [event.clientX, event.clientY]; });
    canvas.addEventListener('click', event => this.pick(event));
    canvas.addEventListener('keydown', event => this.keyboard(event));
    this.reset();
  }

  setVisible(visible) {
    this.visible = visible;
    if (visible) this.resize();
  }

  resize() {
    const {clientWidth: w, clientHeight: h} = this.canvas;
    if (!w || !h) return;
    if (this.w !== w || this.h !== h) {
      const first = !this.w;
      this.w = w;
      this.h = h;
      this.camera.aspect = w / h;
      this.fitOrtho();
      this.camera.updateProjectionMatrix();
      this.renderer.setSize(w, h, false);
      if (first || (this.overview && this.following==null)) this.reset();
    }
    this.schedule();
  }

  fitOrtho() {
    if (!this.camera.isOrthographicCamera) return;
    const a = this.camera.aspect;
    const h = Math.max(26, 36/a);
    Object.assign(this.camera,{left:-h*a,right:h*a,top:h,bottom:-h});
    this.camera.updateProjectionMatrix();
  }

  projection(flat) {
    if (!!this.camera.isOrthographicCamera === flat) return;
    const aspect = this.w / this.h || 1;
    this.camera = flat ? new THREE.OrthographicCamera(-34,34,25,-25,.1,700)
      : new THREE.PerspectiveCamera(42, aspect, .12, 900);
    this.camera.aspect = aspect;
    this.controls.object = this.camera;
    this.controls.minPolarAngle = flat ? .65 : .14;
    this.controls.maxPolarAngle = flat ? 1.06 : Math.PI*.47;
    this.fitOrtho();
    this.reset();
  }

  reset() {
    this.overview=true;
    this.following = null;
    this.controls.target.set(0, this.camera.isOrthographicCamera ? 1.9 : -1.5, 0);
    const fit = Math.max(1, 1.23 / this.camera.aspect);
    this.camera.zoom = 1;
    this.camera.updateProjectionMatrix();
    if (this.camera.isOrthographicCamera) this.camera.position.set(36,53,51);
    else this.camera.position.set(32*fit,48*fit,55*fit);
    this.controls.update();
    this.schedule();
  }

  zoom(factor) {
    this.overview=false;
    if(this.camera.isOrthographicCamera) {
      this.camera.zoom=THREE.MathUtils.clamp(this.camera.zoom/factor,this.controls.minZoom,this.controls.maxZoom);
      this.camera.updateProjectionMatrix();
      this.schedule();
      return;
    }
    const offset = this.camera.position.clone().sub(this.controls.target);
    offset.setLength(THREE.MathUtils.clamp(offset.length() * factor, this.controls.minDistance, this.controls.maxDistance));
    this.camera.position.copy(this.controls.target).add(offset);
    this.controls.update();
    this.schedule();
  }

  keyboard(event) {
    this.overview=false;
    const turn = {ArrowLeft: [-.14, 0], ArrowRight: [.14, 0], ArrowUp: [0, -.1], ArrowDown: [0, .1]}[event.key];
    if (turn) {
      const orbit = new THREE.Spherical().setFromVector3(this.camera.position.clone().sub(this.controls.target));
      orbit.theta += turn[0];
      orbit.phi = THREE.MathUtils.clamp(orbit.phi + turn[1], this.controls.minPolarAngle, this.controls.maxPolarAngle);
      this.camera.position.setFromSpherical(orbit).add(this.controls.target);
      this.controls.update();
    } else if (event.key === '+' || event.key === '=') this.zoom(.82);
    else if (event.key === '-') this.zoom(1.22);
    else return;
    event.preventDefault();
    this.schedule();
  }

  point(index) {
    const width = this.map.width;
    const center = (width - 1) * .5;
    return new THREE.Vector3(index % width - center, height(this.map.tiles[index]), Math.floor(index / width) - center);
  }

  // Sample the same diagonal split as PlaneGeometry so feet and props sit on slopes.
  groundAt(x,z) {
    const {width:w,tiles} = this.map;
    const cell = n => THREE.MathUtils.clamp(n+(w-1)/2, 0, w-1.001);
    const u = cell(x), v = cell(z);
    const i = Math.floor(u)+w*Math.floor(v);
    const a = u%1, b = v%1;
    const y = j => height(tiles[j]);
    if (a+b<=1) return y(i)*(1-a-b)+y(i+1)*a+y(i+w)*b;
    return y(i+w+1)*(a+b-1)+y(i+1)*(1-b)+y(i+w)*(1-a);
  }

  aim(point, distance) {
    this.overview=false;
    const offset = this.camera.position.clone().sub(this.controls.target);
    if (distance && !this.camera.isOrthographicCamera) offset.setLength(distance);
    if (distance && this.camera.isOrthographicCamera) {
      this.camera.zoom = Math.max(this.camera.zoom,2);
      this.camera.updateProjectionMatrix();
    }
    this.controls.target.copy(point);
    this.camera.position.copy(point).add(offset);
    this.controls.update();
    this.schedule();
  }

  locate(index) {
    if (!this.map) return;
    this.following = null;
    this.aim(this.point(index), Math.min(this.controls.getDistance(), 43));
  }

  follow(id) {
    const marker = this.agents.get(id);
    this.following = marker ? id : null;
    if (marker) {
      const unit = marker.group.scale.y;
      this.overview=false;
      const target = marker.group.position.clone().add(new THREE.Vector3(0, .88*marker.group.scale.y, 0));
      const angle = marker.group.rotation.y + .31;
      const dir = new THREE.Vector3(Math.sin(angle),.32,Math.cos(angle));
      for(let d=.65*unit;d<5*unit;d+=.32*unit) {
        const y=this.groundAt(target.x+dir.x*d,target.z+dir.z*d);
        dir.y=Math.max(dir.y,(y+.4*unit-target.y)/d);
      }
      if (this.camera.isOrthographicCamera) {
        dir.y=Math.max(dir.y,.92);
        dir.setLength(100);
        this.camera.zoom=Math.min(this.controls.maxZoom,this.camera.top/(3.35*unit));
        this.camera.updateProjectionMatrix();
      } else dir.multiplyScalar(4.7*unit);
      this.camera.position.copy(target).add(dir);
      this.controls.target.copy(target);
      this.controls.update();
      this.schedule();
    }
  }

  terrain(map) {
    this.map = map;
    // Model units are metres. One terrain unit spans an entire simulation cell.
    this.metre = 1 / map.meters_per_cell;
    this.controls.minDistance = 2.6*this.metre;
    this.data = null;
    this.locationKey = null;
    for(const m of this.agents.values())m.badge.geometry.dispose();
    this.agents.clear();
    this.people.clear();
    this.people.add(...Object.values(this.figures.parts));
    this.land.traverse(object => {
      if (!object.isMesh) return;
      object.geometry.dispose();
      object.material.dispose();
      if (object.isInstancedMesh) object.dispose();
    });
    this.land.clear();
    this.reset();
    buildLandscape(this);
    this.renderer.shadowMap.needsUpdate=true;
  }

  instances(geometry, material, indices, lift = 0, scale = 1) {
    const mesh = new THREE.InstancedMesh(geometry, material, indices.length);
    const dummy = new THREE.Object3D();
    dummy.scale.setScalar(scale);
    indices.forEach((index, i) => {
      dummy.position.copy(this.point(index));
      dummy.position.y += lift;
      dummy.updateMatrix();
      mesh.setMatrixAt(i, dummy.matrix);
    });
    return mesh;
  }

  clearMarkers(group) {
    for (const object of group.children) if (object.isInstancedMesh) object.dispose();
    group.clear();
  }

  update({map, state, selected, layer, family, locations}) {
    if (this.map !== map) this.terrain(map);
    const changed = this.data !== state;
    this.data = state;
    this.selected = selected;
    this.family = family;
    if (changed) {
      const daylight = state.conditions.daylight;
      const weather = {Clear: 1, Overcast: .84, Rain: .7, Storm: .55}[state.conditions.weather] ?? 1;
      const hour = state.conditions.minute / 60;
      const night = THREE.MathUtils.smoothstep(Math.abs(hour-12),6,8);
      this.scene.background.set('#caeaf3').lerp(new THREE.Color('#142643'),night);
      this.scene.fog.color.copy(this.scene.background);
      this.sun.color.set('#fff0d5').lerp(new THREE.Color('#94bfff'),night);
      this.sun.position.set(-49*Math.cos((hour-6)*Math.PI/12),65+daylight*22,31);
      this.sun.intensity = (1.9 + daylight * 1.1) * weather * (1-.55*night);
      this.ambient.intensity = 1.48 + daylight * .42 - .85*night;
      this.sea.material.uniforms.light.value = .91 + daylight * .12 * weather - .68*night;
      this.sea.material.uniforms.phase.value = (state.tick % 2000) * .045;
      this.updatePeople(state);
      this.renderer.shadowMap.needsUpdate=true;
    }
    if (changed || layer !== this.layer) {
      this.layer = layer;
      this.clearMarkers(this.resources);
      this.clearMarkers(this.homes);
      if (layer === 'resources') {
        const bins = {food: [], timber: [], stone: []};
        map.tiles.forEach((tile, i) => {
          if (state.food[i] >= 1) bins.food.push(i);
          else if (tile.timber) bins.timber.push(i);
          else if (tile.stone) bins.stone.push(i);
        });
        for (const [key, indices] of Object.entries(bins)) if (indices.length) {
          this.resources.add(this.instances(this.pointer, this.materials[key], indices, .33, .76));
        }
      } else if (layer === 'homes' && state.society.homes.length) {
        this.homes.add(this.instances(this.pointer, this.materials.pin, [...new Set(state.society.homes)], .48, 1.75));
      }
    }
    const key = JSON.stringify(locations);
    if (key !== this.locationKey) {
      this.locationKey = key;
      this.clearMarkers(this.pins);
      for (const [tone, indices] of Object.entries(locations)) if (indices.length) {
        this.pins.add(this.instances(this.ring, this.materials[tone], indices, .22, tone === 'pin' ? 1.75 : .82));
      }
    }
    for (const [id, marker] of this.agents) marker.badge.visible = id === selected || family.has(id);
    this.portraits.update(this.agents,selected);
    this.resize();
  }

  updatePeople(state) {
    const active = new Set();
    const occupants = new Map();
    for (const a of state.agents) if(a.activity!=='Dead') {
      if(!occupants.has(a.position)) occupants.set(a.position,[]);
      occupants.get(a.position).push(a.id);
    }
    for (const agent of state.agents) {
      if (agent.activity === 'Dead') continue;
      active.add(agent.id);
      const position = this.point(agent.position);
      const crowd=occupants.get(agent.position);
      if(crowd.length>1) {
        const index=crowd.indexOf(agent.id);
        const angle=index*2.4;
        const radius=1.65*this.metre*Math.sqrt(index+1);
        position.x+=Math.sin(angle)*radius;
        position.z+=Math.cos(angle)*radius;
        position.y=this.groundAt(position.x,position.z);
        if(position.y<.04) position.copy(this.point(agent.position));
      }
      if (this.map.tiles[agent.position].spring) {
        // Stand at the edge of the water, including when several agents share a spring.
        const bank = crowd.indexOf(agent.id)*2.4 + .4;
        const center = this.point(agent.position);
        position.x = center.x + .36*Math.sin(bank);
        position.z = center.z + .36*Math.cos(bank);
        position.y = this.groundAt(position.x,position.z);
      }
      const age = agent.life.starting_age + Math.floor((state.tick - agent.life.born_at) / state.society.ticks_per_age_year);
      let marker = this.agents.get(agent.id);
      if (!marker) {
        const group = new THREE.Group();
        const badge = new THREE.Mesh(this.ring.clone(), this.materials.pin);
        badge.position.y = .028;
        group.add(badge);
        group.position.copy(position);
        group.rotation.y = random(agent.id + 19)() * Math.PI * 2;
        marker = {group, badge, position, name: agent.name, seed:state.seed, stride: 0, phase: 0};
        this.agents.set(agent.id, marker);
        this.people.add(group);
      }
      if(marker.age!==age) {
        marker.age=age;
        marker.look=appearance(state.seed,agent.id,age);
      }
      marker.activity=agent.activity;
      marker.group.scale.setScalar(this.metre*(.56+.44*Math.min(1,age/18))*marker.look.height);
      if (!position.equals(marker.position)) {
        const from = marker.group.position;
        if (Math.hypot(position.x - from.x, position.z - from.z) > .03) {
          marker.group.rotation.y = Math.atan2(position.x - from.x, position.z - from.z);
        }
      }
      marker.position = position;
      if (this.motion.matches || marker.group.position.distanceTo(position) > 2.5) marker.group.position.copy(position);
    }
    for (const [id, marker] of this.agents) if (!active.has(id)) {
      marker.badge.geometry.dispose();
      this.people.remove(marker.group);
      this.agents.delete(id);
    }
  }

  fitFeet({group,badge,look}) {
    const {x,y,z}=group.position;
    const scale=group.scale.y;
    const cos=Math.cos(group.rotation.y),sin=Math.sin(group.rotation.y);
    const sample=(dx,dz)=>(this.groundAt(x+scale*(dx*cos+dz*sin),z+scale*(dz*cos-dx*sin))-y)/scale;
    const feet=group.userData.feet ??= {};
    for(const side of [-1,1])feet[side]=THREE.MathUtils.clamp(sample(side*.118*look.width,.04),-.14,.14);
    if(!badge.visible)return;
    const p=badge.geometry.attributes.position;
    const original=this.ring.attributes.position;
    for(let i=0;i<p.count;i++)
      p.setY(i,original.getY(i)+sample(p.getX(i),p.getZ(i)));
    p.needsUpdate=true;
  }

  clearSightline(marker) {
    const close = marker && (this.camera.isOrthographicCamera ? this.camera.zoom>12 : this.controls.getDistance()<5);
    if (!close && !this.clearing) return;
    this.clearing=!!close;
    const target = marker?.group.position;
    const dir = this.camera.position.clone().sub(this.controls.target);
    const range = Math.min(8,Math.hypot(dir.x,dir.z));
    const slope = dir.y / Math.hypot(dir.x,dir.z);
    dir.setY(0).normalize();
    const hiddenMatrix = new THREE.Matrix4().makeScale(0,0,0);
    for(const mesh of this.land.children) {
      const {obstacles,hidden}=mesh.userData;
      if(!obstacles)continue;
      let dirty=false;
      for(let i=0;i<obstacles.length;i++) {
        const [matrix,,p]=obstacles[i];
        let hide=false;
        if(close){
          const x=p.x-target.x,z=p.z-target.z;
          const along=x*dir.x+z*dir.z;
          const across=x*dir.z-z*dir.x;
          hide=along>-.45 && along<range+.5 && Math.abs(across)<.74 &&
            p.y+2.55>target.y+along*slope;
        }
        if(hide===hidden.has(i))continue;
        if(hide)hidden.add(i);
        else hidden.delete(i);
        mesh.setMatrixAt(i,hide?hiddenMatrix:matrix);
        dirty=true;
      }
      if(dirty){
        mesh.instanceMatrix.needsUpdate=true;
        this.renderer.shadowMap.needsUpdate=true;
      }
    }
  }

  schedule() {
    if (!this.visible || this.frame) return;
    this.frame = requestAnimationFrame(now => {
      const dt=Math.min(3,Math.max(.5,(now-(this.lastFrame||now-16))/16.67));
      this.lastFrame=now;
      this.frame = 0;
      let moving = false;
      for (const marker of this.agents.values()) {
        if (marker.group.position.distanceToSquared(marker.position) > 1e-8) {
          marker.phase += .45*dt;
          marker.stride = Math.min(.59, marker.group.position.distanceTo(marker.position) * 2.5);
          marker.group.position.lerp(marker.position,1-Math.pow(.79,dt));
          const p=marker.group.position;
          p.y=this.groundAt(p.x,p.z);
          moving = true;
        } else { marker.group.position.copy(marker.position); marker.stride = 0; }
      }
      const follow = this.agents.get(this.following);
      if (follow) {
        const target=follow.group.position.clone();
        target.y+=.88*follow.group.scale.y;
        if(target.distanceToSquared(this.controls.target)>1e-9)this.aim(target);
      }
      this.clearSightline(follow);
      if(moving || this.wasMoving)this.renderer.shadowMap.needsUpdate=true;
      this.wasMoving=moving;
      this.controls.update();
      this.compass.style.transform = `rotate(${this.controls.getAzimuthalAngle()}rad)`;
      // Retain depth precision at island scale and let the lens get close at eye level.
      const near=this.camera.isOrthographicCamera ? .1 : Math.min(.12,this.controls.getDistance()*.025);
      if (near!==this.camera.near) {
        this.camera.near=near;
        this.camera.updateProjectionMatrix();
      }
      this.camera.updateMatrixWorld();
      const close=this.camera.isOrthographicCamera ? this.camera.top/this.camera.zoom<2 : this.controls.getDistance()<4;
      this.cover.update(this,close);
      const dots=this.dots.geometry;
      let count=0;
      const visible=[];
      for(const marker of this.agents.values()) {
        const p=this.project(marker,.93);
        if(p.x < -this.h*.52 || p.x > this.w+this.h*.52 || p.y < -this.h*.52 || p.y > this.h*1.52)continue;
        const size=Math.abs(this.project(marker,1.8).y-this.project(marker,0).y);
        if(!close && size<9 && p.visible) {
          const {x,y,z}=marker.group.position;
          dots.attributes.position.setXYZ(count,x,y+.93*marker.group.scale.y,z);
          const type=marker.badge.visible ? 'pin' : marker.age<18 ? 'child' : 'adult';
          this.materials[type].color.toArray(dots.attributes.color.array,3*count++);
        }
        if(size<3 && !close)continue;
        marker.group.userData.distant=size<36;
        if(!marker.group.userData.distant || marker.badge.visible)this.fitFeet(marker);
        visible.push(marker);
      }
      dots.setDrawRange(0,count);
      dots.attributes.position.needsUpdate=dots.attributes.color.needsUpdate=true;
      this.figures.draw(visible);
      this.renderer.render(this.scene, this.camera);
      this.updateLabel();
      if (moving) this.schedule();
    });
  }

  project(marker, height = 2.04) {
    const point = marker.group.position.clone();
    point.y += height * marker.group.scale.y;
    point.project(this.camera);
    return {x: (point.x + 1) * .5 * this.w, y: (1 - point.y) * .5 * this.h,
      visible: Math.abs(point.x) <= 1 && Math.abs(point.y) <= 1 && point.z >= -1 && point.z <= 1};
  }

  updateLabel() {
    const marker = this.agents.get(this.selected);
    const point = marker && this.project(marker);
    this.label.hidden = !this.visible || !point?.visible;
    if (this.label.hidden) return;
    this.label.textContent = marker.name;
    this.label.style.left = `${point.x}px`;
    this.label.style.top = `${point.y}px`;
  }

  pick(event) {
    if (!this.press || Math.hypot(event.clientX - this.press[0], event.clientY - this.press[1]) > 6) return;
    const rect = this.canvas.getBoundingClientRect();
    let nearest;
    let threshold = 14;
    for (const [id, marker] of this.agents) {
      const point = this.project(marker, .93);
      if (!point.visible) continue;
      const head=this.project(marker,1.59);
      const foot=this.project(marker,.18);
      const y=THREE.MathUtils.clamp(event.clientY-rect.top,Math.min(head.y,foot.y),Math.max(head.y,foot.y));
      const distance=Math.hypot(point.x-(event.clientX-rect.left),y-(event.clientY-rect.top));
      if (distance < threshold) { threshold = distance; nearest = id; }
    }
    if (nearest !== undefined) this.select(nearest);
  }
}
