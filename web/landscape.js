import * as THREE from 'three';

export function random(seed) {
  let n = seed | 0;
  return () => {
    n = (n + 0x6d2b79f5) | 0;
    let x = Math.imul(n ^ n >>> 15, n | 1);
    x ^= x + Math.imul(x ^ x >>> 7, x | 61);
    return ((x ^ x >>> 14) >>> 0) / 4294967296;
  };
}

export function height(tile) {
  const e = tile.elevation;
  return tile.biome === 'Ocean' ? Math.min(-.12, e * 6) : .08 + e * 8 + Math.max(0, e - .58) * 10;
}

export function ocean() {
  return new THREE.ShaderMaterial({
    uniforms: { phase: {value: 0}, light: {value: 1}, horizon:{value:new THREE.Color('#caeaf3')}, shelf: {value: null}, span: {value: 1} },
    vertexShader: `
      varying vec3 world;
      void main() {
        world = (modelMatrix * vec4(position, 1.)).xyz;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.);
      }`,
    fragmentShader: `
      varying vec3 world;
      uniform float phase, light, span;
      uniform sampler2D shelf;
      uniform vec3 horizon;
      float hash(vec2 p) { return fract(sin(dot(p,vec2(41.1,289.7)))*43758.54); }
      void main() {
        vec2 p = world.xz;
        vec2 uv = p / span + .5;
        float edge = max(abs(p.x),abs(p.y));
        float depth = texture2D(shelf, uv).r * 4. + max(0.,edge-span*.5+.5)*.4;
        float wave = sin(p.x * 1.6 + p.y * 2.4 + phase + .7*sin(p.y*2.));
        float d = depth + wave*.028;
        d += smoothstep(span*.5-1.,span*.5+2.,edge)*.66;
        vec3 sea = mix(vec3(.03,.66,.57),vec3(.012,.31,.42),smoothstep(.15,1.6,d));
        sea = mix(sea,vec3(.015,.15,.28),smoothstep(1.,4.,d));
        sea += vec3(.32,.25,.17)*(1.-smoothstep(.02,.25,d));
        float foam = 1.-smoothstep(.012,.049,abs(d-.195));
        foam += .48*(1.-smoothstep(.008,.024,abs(d-.47)))*smoothstep(-.4,.4,wave);
        sea = mix(sea,vec3(.85,1.,.94),.86*foam);
        vec2 q = vec2(p.x*.86-p.y*.5,p.y*.86+p.x*.5)*vec2(.52,2.35);
        q.y += .2*sin(q.x*2.+phase);
        float h = hash(floor(q));
        vec2 a = fract(q)-.5;
        float shine = 1.-smoothstep(.035,.085,abs(a.y)+a.x*a.x*1.6);
        sea += vec3(.44,.66,.7)*shine*pow(h,10.)*(.58+.38*sin(phase+h*83.));
        sea = mix(sea*light,horizon,smoothstep(118.,236.,length(cameraPosition-world)));
        gl_FragColor = vec4(sea,1.);
        #include <colorspace_fragment>
      }`,
  });
}

export function buildLandscape(view) {
  const {map, land, sea} = view;
  const {width, tiles} = map;
  const rand = random(map.seed ^ 4821);
  const palette = {Ocean: '#f8de9f', Beach: '#ffdf9f', Meadow: '#acce67', Forest: '#79ad61', Highland: '#a49787'};
  const ground = new THREE.PlaneGeometry(width-1, width-1, width-1, width-1).rotateX(-Math.PI/2);
  const colors = new Float32Array(tiles.length*3);
  const depths = new Uint8Array(tiles.length);
  tiles.forEach((tile,i) => {
    const y = height(tile);
    ground.attributes.position.setY(i,y);
    // Use distance to actual land to avoid foam over submerged ridges.
    if (tile.biome === 'Ocean') {
      let distance = 11;
      const tx=i%width, tz=Math.floor(i/width);
      for(let z=Math.max(0,tz-10);z<=Math.min(width-1,tz+10);z++)
        for(let x=Math.max(0,tx-10);x<=Math.min(width-1,tx+10);x++)
          if(tiles[z*width+x].biome!=='Ocean') distance=Math.min(distance,Math.hypot(x-tx,z-tz));
      depths[i] = Math.min(255,(.32*distance+Math.min(.12,-.14*y))*64);
    }
    const c = new THREE.Color(palette[tile.biome]);
    if (tile.biome === 'Highland') c.lerp(new THREE.Color('#f7f4e5'),THREE.MathUtils.smoothstep(tile.elevation,.77,.94));
    else if (y < 1.3) c.lerp(new THREE.Color(palette.Beach),1-THREE.MathUtils.smoothstep(y,.65,1.3));
    c.multiplyScalar(.86+rand()*.24).toArray(colors,i*3);
  });
  const tex = new THREE.DataTexture(depths,width,width,THREE.RedFormat);
  tex.magFilter = tex.minFilter = THREE.LinearFilter;
  tex.needsUpdate = true;
  sea.material.uniforms.shelf.value?.dispose();
  sea.material.uniforms.shelf.value = tex;
  sea.material.uniforms.span.value = width;
  ground.setAttribute('color', new THREE.BufferAttribute(colors,3));
  ground.computeVertexNormals();
  const matte = opts => new THREE.MeshLambertMaterial({flatShading:true,...opts});
  view.surface = new THREE.Mesh(ground,matte({vertexColors:true}));
  view.surface.receiveShadow = true;
  view.surface.castShadow = true;
  land.add(view.surface);

  // Batches keep the draw count independent of forest density.
  let anchor;
  const batches = {
    stone: [new THREE.DodecahedronGeometry(1),[]],
    trunk: [new THREE.CylinderGeometry(.7,1,1,6),[]],
    pine: [new THREE.ConeGeometry(1,1,7),[]],
    leaf: [new THREE.IcosahedronGeometry(1,0),[]],
    blade: [new THREE.ConeGeometry(1,1,3),[]],
    pond: [new THREE.SphereGeometry(1,12,6),[]],
  };
  const dummy = new THREE.Object3D();
  const put = (kind,color,x,y,z,w,h,d,tilt=0) => {
    dummy.position.set(x,y,z);
    dummy.scale.set(w,h,d);
    dummy.rotation.set(0,rand()*6.28,tilt);
    dummy.updateMatrix();
    batches[kind][1].push([dummy.matrix.clone(),new THREE.Color(color),anchor]);
  };
  const pick = colors => colors[Math.floor(rand()*colors.length)];
  const pine = ['#176357','#247457','#2e7658','#3f8760','#4c9159'];
  const leaf = ['#78ae3d','#a3c549','#5d9d48','#e0b94e','#7dbd55','#438753'];
  tiles.forEach((tile,i) => {
    const {biome,elevation:e} = tile;
    if (biome === 'Ocean') return;
    const center = view.point(i);
    const x = center.x + (rand()>.5 ? .37 : -.37);
    const z = center.z + (rand()-.5)*.8;
    const y = view.groundAt(x,z);
    anchor = new THREE.Vector3(x,y,z);
    if (tile.spring) {
      put('pond','#41deed',center.x,center.y+.005,center.z,.23,.018,.23);
      for(let j=0;j<8;j++) {
        const a=j*Math.PI/4;
        put('stone','#bdb7a0',center.x+.23*Math.cos(a),center.y+.009,center.z+.23*Math.sin(a),.044,.03+rand()*.04,.041);
      }
      return;
    }
    if ((biome==='Forest' && rand()<.69) || (biome==='Meadow' && rand()<.037)) {
      const s = .46+rand()*.58;
      put('trunk','#835431',x,y+.34*s-.08,z,.046*s,1.16*s,.046*s);
      if ((e>.45 || rand()<.44) && biome==='Forest') {
        const base = new THREE.Color(pick(pine));
        for(let j=0;j<3;j++) {
          const r = (.59-j*.105)*s;
          put('pine',base.clone().multiplyScalar(.78+j*.28),x,y+(.89+j*.39)*s,z,r,(1.09-j*.08)*s,r);
        }
      } else {
        const base = new THREE.Color(pick(leaf));
        put('stone',base,x,y+1.05*s,z,.61*s,.69*s,.59*s);
        for(let j=0;j<3;j++) {
          const a = j*2.094;
          put('leaf',base.clone().multiplyScalar(.82+rand()*.46),x+.34*s*Math.sin(a),y+(.88+rand()*.42)*s,z+.34*s*Math.cos(a),.46*s,.47*s,.44*s);
        }
      }
    } else if (biome==='Highland' || tile.stone || rand()<.05) {
      const s = (biome==='Highland'?.35:.1)+rand()*(biome==='Highland'?.6:.24);
      const color = e>.86 ? '#f7f6ee' : pick(['#a09784','#b7ab96','#837f74','#c9b99e']);
      put('stone',color,x,y-.09,z,s,s*(.55+rand()*.85),s*.8,.4*rand());
      put('stone',color,x+s*.7,y-.055,z+s*.3,s*.55,s*.56,s*.6);
    } else if (biome!=='Beach') {
      if(tile.food_capacity>0) {
        put('leaf','#599443',x,y+.025,z,.082,.056,.082);
        for(let j=0;j<4;j++) put('leaf','#ed6236',x+Math.sin(j*2)*.04,y+.061,z+Math.cos(j*2)*.04,.008,.009,.008);
      } else {
        const color=pick(['#79ad46','#d5d968','#699a49']);
        for(let j=-1;j<=1;j++) put('blade',color,x+j*.009,y+.008,z,.006,.016+rand()*.016,.006,j*.49);
        if(rand()<.26) put('leaf',pick(['#fff6d3','#ffc52d','#ef9869']),x,y+.023,z,.007,.006,.007);
      }
    }
  });
  for(const [kind,[geometry,entries]] of Object.entries(batches)) {
    const mesh = new THREE.InstancedMesh(geometry,matte(),entries.length);
    entries.forEach(([matrix,color],i)=>{mesh.setMatrixAt(i,matrix);mesh.setColorAt(i,color)});
    if (['stone','trunk','pine','leaf'].includes(kind)) {
      // Cull whole plants in the sightline, keeping every branch with its trunk.
      mesh.userData.obstacles = entries;
      mesh.userData.hidden = new Set();
      mesh.computeBoundingSphere();
    }
    mesh.castShadow = kind!=='blade' && kind!=='pond';
    mesh.receiveShadow = true;
    land.add(mesh);
  }
}

// Detail only the nine terrain cells around the camera target. Seeding each
// cell separately keeps the ground cover fixed as the camera crosses a border.
export class GroundCover {
  constructor(scene) {
    const material=new THREE.MeshLambertMaterial({flatShading:true});
    this.grass=new THREE.InstancedMesh(new THREE.ConeGeometry(1,1,3),material,9*135*3);
    this.stones=new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1),material,9*135*2);
    for(const batch of [this.grass,this.stones]) {
      batch.count=0;
      batch.receiveShadow=true;
      batch.frustumCulled=false;
      scene.add(batch);
    }
  }

  update(view,close) {
    const {width,seed,tiles}=view.map;
    this.grass.visible=this.stones.visible=close;
    if(!close)return;
    const center=(width-1)/2;
    const cx=Math.round(view.controls.target.x+center);
    const cz=Math.round(view.controls.target.z+center);
    const key=[seed,cx,cz].join('/');
    if(key===this.key)return;
    this.key=key;
    this.grass.count=this.stones.count=0;
    const shape=new THREE.Object3D();
    const color=new THREE.Color();
    function place(mesh,tint,x,y,z,w,h,d,tilt=0) {
      shape.position.set(x,y,z);
      shape.scale.set(w,h,d);
      shape.rotation.set(0,x*33,tilt);
      shape.updateMatrix();
      mesh.setMatrixAt(mesh.count,shape.matrix);
      mesh.setColorAt(mesh.count++,color.set(tint));
    }
    for(let j=cz-1;j<=cz+1;j++)for(let i=cx-1;i<=cx+1;i++){
      if(i<1 || j<1 || i>=width-1 || j>=width-1)continue;
      const index=j*width+i;
      const tile=tiles[index];
      if(tile.biome==='Ocean')continue;
      const sand=tile.biome==='Beach';
      const rocky=sand || tile.biome==='Highland';
      const rand=random(seed ^ Math.imul(index,0x2c1b3c6d));
      for(let k=0;k<135;k++){
        const dx=rand()-.5, dz=rand()-.5;
        if(Math.hypot(dx,dz)<(tile.spring?.26:.053))continue;
        const x=i-center+dx, z=j-center+dz;
        const y=view.groundAt(x,z);
        if(y<.012)continue;
        const size=(.055+rand()*.145)*view.metre;
        if(rocky || rand()<.15) {
          const tint=sand ? (rand()<.5?'#cdac77':'#f2d6aa') : (rand()<.5?'#8b846e':'#bbb59a');
          place(this.stones,tint,x,y,z,size,size*.57,size*.76);
          place(this.stones,tint,x+size*1.38,view.groundAt(x+size*1.38,z),z,size*.42,size*.29,size*.46);
        } else {
          const h=size*1.7;
          const tint=rand()<.3?'#c2cc56':rand()<.5?'#86af42':'#699340';
          for(let side=-1;side<=1;side++){
            const bx=x+side*size*.46;
            place(this.grass,tint,bx,view.groundAt(bx,z)+h*.32,z,size*.23,h,size*.28,-side*.5);
          }
          if(rand()<.13)place(this.stones,rand()<.55?'#fff8ca':'#ffaf22',x,y+h*.8,z,size*.32,size*.25,size*.32);
        }
      }
    }
    for(const mesh of [this.grass,this.stones]){
      mesh.instanceMatrix.needsUpdate=true;
      if(mesh.instanceColor)mesh.instanceColor.needsUpdate=true;
    }
  }
}
