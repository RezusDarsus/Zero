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
      put('pond','#41deed',center.x,center.y+.045,center.z,.48,.12,.48);
      for(let j=0;j<8;j++) {
        const a=j*Math.PI/4;
        put('stone','#bdb7a0',center.x+.48*Math.cos(a),center.y+.04,center.z+.48*Math.sin(a),.13,.09+rand()*.12,.12);
      }
      return;
    }
    if ((biome==='Forest' && rand()<.69) || (biome==='Meadow' && rand()<.037)) {
      const s = .62+rand()*.75;
      put('trunk','#835431',x,y+.34*s-.12,z,.092*s,1.06*s,.092*s);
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
        put('leaf','#599443',x,y+.09,z,.31,.26,.31);
        for(let j=0;j<4;j++) put('leaf','#ed6236',x+Math.sin(j*2)*.16,y+.27,z+Math.cos(j*2)*.16,.061,.063,.061);
      } else {
        const color=pick(['#79ad46','#d5d968','#699a49']);
        for(let j=-1;j<=1;j++) put('blade',color,x+j*.055,y+.06,z,.038,.16+rand()*.17,.04,j*.49);
        if(rand()<.26) put('leaf',pick(['#fff6d3','#ffc52d','#ef9869']),x,y+.22,z,.067,.06,.067);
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
