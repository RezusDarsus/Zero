import * as THREE from 'three';
import {random} from './landscape.js';

const tones = ['#74412f','#99583b','#b87351','#c0875c','#d59771','#e6aa7c','#f0bd92','#804930'];
const hair = ['#251c1e','#45302b','#352117','#642d1d','#985026','#ce8933','#33272b','#552f20'];
const fabrics = ['#dd5330','#117787','#ed9934','#7c517c','#48763c','#cc4660','#3277ba','#a75635','#428f81','#513f78','#f1c378'];
const trims = ['#fbe4a5','#90dcd0','#ffa842','#f69073','#ebedda'];
const ageStage = age => age < 18 ? 0 : age < 50 ? 1 : age < 65 ? 2 : 3;

export function appearance(seed,id,age) {
  const rand = random(seed ^ Math.imul(id+1,0x9e3779b1));
  const pick = items => new THREE.Color(items[Math.floor(rand()*items.length)]);
  const skin = pick(tones);
  const locks = pick(hair).lerp(new THREE.Color('#e7dfca'),[0,0,.36,.82][ageStage(age)]);
  const shirt = pick(fabrics);
  const trim = pick(trims);
  const style = (id + seed + Math.floor(id/7)*2) % 7;
  const height = .9+rand()*.21;
  const width = .84+rand()*.34;
  const beard = rand()<.33 && age>=20;
  return {
    skin,hair:locks,shirt,trim,style,height,width,beard,ageStage:ageStage(age),
    tunic:rand()<.5,band:rand()<.32,earrings:rand()<.35,bag:rand()<.57,
    face:.92+rand()*.14, eyeGap:.081+rand()*.032,
    blush:skin.clone().lerp(new THREE.Color('#bc4931'),.4),
    pants:pick(['#253748','#4b413c','#384d4a','#664434']),
    boots:pick(['#583322','#412c24','#793f22']),belt:new THREE.Color('#6e422a'),
    eyes:new THREE.Color('#251a20'),gold:new THREE.Color('#ffcc59'),white:new THREE.Color('#fff7db'),
    shade:shirt.clone().multiplyScalar(.66), mouth:new THREE.Color('#783832'),
    highlights:locks.clone().multiplyScalar(1.26),
  };
}

// Each pose uses the same local coordinates for the island and the portrait camera.
export function createFigures(parent, capacity) {
  const material = new THREE.MeshStandardMaterial({roughness:.92,flatShading:true});
  const parts = {
    round: new THREE.InstancedMesh(new THREE.SphereGeometry(1,10,8),material,capacity*50),
    cloth: new THREE.InstancedMesh(new THREE.CylinderGeometry(1,.82,1,10),material,capacity*24),
    ring: new THREE.InstancedMesh(new THREE.TorusGeometry(1,.13,4,12).rotateX(Math.PI/2),material,capacity*5),
  };
  const dummy = new THREE.Object3D();
  const matrix = new THREE.Matrix4();
  for(const mesh of Object.values(parts)) {
    mesh.count=0;
    mesh.frustumCulled=false;
    mesh.castShadow=true;
    parent.add(mesh);
  }
  function pose({group,look:l,stride=0,phase=0,activity},portrait=false) {
    group.updateMatrix();
    function add(kind,color,x,y,z,w,h,d,rx=0,rz=0) {
      dummy.position.set(x,y,z);
      dummy.scale.set(w,h,d);
      dummy.rotation.set(rx,0,rz);
      dummy.updateMatrix();
      const mesh = parts[kind];
      const i=mesh.count++;
      mesh.setMatrixAt(i,matrix.multiplyMatrices(group.matrix,dummy.matrix));
      mesh.setColorAt(i,l[color]);
    }
    const sway = Math.sin(phase)*stride;
    const seated = !portrait && !stride && activity==='Resting';
    const working = !portrait && ['Crafting','Experimenting','Eating','Drinking'].includes(activity);
    const bob = seated ? -.43 : Math.abs(Math.sin(phase))*stride*.056;
    const W = l.width;
    const head = 1.42+bob;
    const face = l.face;
    add('cloth','shirt',0,.93+bob,0,.266*W,.45,.195);
    add('cloth','shade',0,.706+bob,0,.218*W,l.tunic?.27:.145,.171,Math.PI);
    add('cloth','belt',0,.781+bob,0,.246*W,.076,.184);
    add('round','gold',0,.781+bob,.186,.045,.042,.012);
    add('cloth','skin',0,1.167+bob,0,.122,.19,.124);
    if(l.bag && !group.userData.distant) {
      add('round','belt',.24*W,.735+bob,.044,.102,.123,.129);
      add('cloth','belt',.014, .97+bob,.18,.027,.51,.016,0,.85);
    }
    add('round','trim',0,1.133+bob,0,.266*W,.086,.211);
    if(!group.userData.distant) add('round','trim',-.13,1.073+bob,.174,.052,.111,.032,.22,-.5);
    add('round','gold',.014,1.084+bob,.213,.034,.037,.019);
    if(!portrait && group.userData.distant) {
      add('round','skin',0,head,.013,.277*face,.282,.257);
      add('round','hair',0,head+.122,-.041,.299*face,.226,.286);
      for(const side of [-1,1]) {
        add('cloth','shirt',side*.264*W,.94+bob,0,.085,.32,.09);
        add('cloth','pants',side*.117*W,.36+bob,side*sway*.12,.108,.68,.114,-side*sway);
      }
      return;
    }
    // Face, ears, brows and catchlights.
    add('round','skin',0,head,.013,.277*face,.282,.257);
    add('round','skin',0,head-.033,.261,.039,.043,.038);
    add('round','mouth',0,head-.112,.242,.048,.011,.01);
    for(const s of [-1,1]) {
      const x=s*l.eyeGap;
      add('round','skin',s*.266*face,head-.024,0,.055,.069,.05);
      if(l.earrings) add('round','gold',s*.278*face,head-.091,.02,.028,.035,.028);
      add('round','eyes',x,head+.004,.25,.031,.045,.021);
      add('round','white',x-.008,head+.023,.27,.009,.01,.006);
      add('round','hair',x,head+.079,.237,.053,.012,.016,0,s*.12);
      add('round','blush',s*.153,head-.057,.218,.044,.022,.012);
    }
    add('round','hair',0,head+.122,-.041,.299*face,.226,.286);
    if(l.style===0 || l.style===5) {
      // Coils or twin knots
      const count=l.style===0?10:2;
      for(let i=0;i<count;i++){
        const a=i*Math.PI*2/count;
        add('round',i%3?'hair':'highlights',.224*Math.cos(a),head+(count===2?.28:.184),.209*Math.sin(a)-.036,.134,.144,.135);
      }
    }
    if(l.style===1 || l.style===4) {
      add('round','hair',0,head+.343,-.117,.16,.154,.164);
      add('ring','trim',0,head+.26,-.109,.147,.15,.145);
    }
    if(l.style===2 || l.style===4 || l.style===5) {
      add('round','hair',0,head-.054,-.181,.299,.34,.174);
      for(const s of [-1,1]) {
        add('round','hair',s*.252,head-.062,.06,.068,.212,.102,0,s*.12);
        if(l.style===2) add('round','hair',s*.253,head-.25,.066,.079,.148,.08);
      }
    }
    if(l.style!==3) {
      add('round','highlights',-.098,head+.193,.165,.191,.088,.112,0,.32);
      add('round','hair',.147,head+.174,.144,.126,.087,.124,0,-.48);
    }
    if(l.band) add('ring','trim',0,head+.144,-.026,.295*face,.29,.293);
    if(l.beard) {
      add('round','hair',0,head-.177,.055,.242,.147,.201);
      for(const s of [-1,1]) add('round','hair',s*.057,head-.084,.252,.073,.024,.02,0,-s*.19);
    }
    for(const s of [-1,1]) {
      const swing=s*sway;
      const arm=working ? 1.02 : seated ? .58 : -swing;
      const shoulder=1.079+bob;
      const x=s*.266*W;
      add('cloth','shirt',x,shoulder-.102*Math.cos(arm),.102*Math.sin(arm),.101,.243,.099,-arm,s*.1);
      add('cloth','skin',x+s*.023,shoulder-.30*Math.cos(arm),.30*Math.sin(arm),.067,.235,.069,-arm);
      add('round','skin',x+s*.023,shoulder-.419*Math.cos(arm),.419*Math.sin(arm),.074,.09,.078,-arm);
      add('cloth','trim',x+s*.023,shoulder-.36*Math.cos(arm),.36*Math.sin(arm),.073,.048,.074,-arm);
      if(!portrait) {
        const footLift=Math.max(0,Math.cos(phase)*s)*stride*.18;
        const leg=seated ? 1.38 : swing;
        const foot=seated ? .56 : .51*Math.sin(leg);
        const base=seated ? .11 : .105+footLift+(group.userData.feet?.[s] || 0);
        const hip=.66+bob;
        add('cloth','pants',s*.118*W,(hip+base)/2,foot/2,.103,Math.hypot(hip-base,foot)+.06,.108,-Math.atan2(foot,hip-base));
        add('round','boots',s*.118*W,base,.055+foot,.11,.108,.163);
        add('cloth','boots',s*.118*W,base+.081,foot,.105,.132,.105,-leg*.5);
      }
    }
  }
  return {parts,draw(markers,portrait=false){
    for(const mesh of Object.values(parts)) mesh.count=0;
    for(const marker of markers) pose(marker,portrait);
    for(const mesh of Object.values(parts)){
      mesh.instanceMatrix.needsUpdate=true;
      if(mesh.instanceColor) mesh.instanceColor.needsUpdate=true;
    }
  }};
}

// Draw four matching busts in a single offscreen pass. Only redraw on page or appearance changes.
export class Portraits {
  constructor(renderer,select) {
    this.renderer=renderer;
    this.select=select;
    this.page=0;
    this.scene=new THREE.Scene();
    const key=new THREE.DirectionalLight('#ffefdc',2.35);
    key.position.set(-2,3,4);
    this.scene.add(key,new THREE.HemisphereLight('#fffaff','#f3e2ce',1.65));
    this.scene.background=new THREE.Color('#b8dcd3');
    this.figures=createFigures(this.scene,4);
    this.camera=new THREE.OrthographicCamera(-2,2,.5,-.5,.01,10);
    this.camera.position.set(0,1.415,3);
    this.target=new THREE.WebGLRenderTarget(448,112,{samples:4});
    this.target.texture.colorSpace=THREE.SRGBColorSpace;
    this.row=document.querySelector('#portraits');
    this.container=document.querySelector('#roster');
    this.container.querySelectorAll('button[data-shift]').forEach(b=>b.onclick=()=>{
      this.page=(this.page+Number(b.dataset.shift)+this.pages)%this.pages;
      this.paint();
    });
  }
  update(agents,selected) {
    this.list=[...agents.entries()];
    this.pages=Math.max(1,Math.ceil(this.list.length/4));
    this.page=Math.min(this.page,this.pages-1);
    if(selected!==this.selected && selected!=null) {
      const at=this.list.findIndex(([id])=>id===selected);
      if(at>=0)this.page=Math.floor(at/4);
    }
    this.selected=selected;
    this.paint();
  }
  paint() {
    const slice=this.list.slice(this.page*4,this.page*4+4);
    this.container.hidden=!slice.length;
    const key=slice.map(([id,m])=>[id,m.seed,m.look.ageStage,m.look.beard].join('/')).join(',');
    if(key!==this.key) {
      this.key=key;
      this.figures.draw(slice.map(([,m],i)=>{
        const group=new THREE.Group();
        group.position.x=i-1.5;
        group.rotation.y=.24;
        return {group,look:m.look};
      }),true);
      const r=this.renderer;
      const previous=r.getRenderTarget();
      const shadowPending=r.shadowMap.needsUpdate;
      r.setRenderTarget(this.target);
      r.render(this.scene,this.camera);
      const pixels=new Uint8Array(448*112*4);
      r.readRenderTargetPixels(this.target,0,0,448,112,pixels);
      r.setRenderTarget(previous);
      r.shadowMap.needsUpdate=shadowPending;
      this.row.replaceChildren(...slice.map(([id,m],i)=>{
        const button=document.createElement('button');
        button.dataset.id=id;
        button.title='Follow '+m.name;
        const canvas=document.createElement('canvas');
        canvas.width=canvas.height=112;
        const ctx=canvas.getContext('2d');
        const img=ctx.createImageData(112,112);
        for(let y=0;y<112;y++){
          const offset=((111-y)*448+i*112)*4;
          img.data.set(pixels.subarray(offset,offset+448),y*448);
        }
        ctx.putImageData(img,0,0);
        button.append(canvas,m.name);
        button.onclick=()=>this.select(id);
        return button;
      }));
    }
    for(const b of this.row.children)b.setAttribute('aria-pressed',String(Number(b.dataset.id)===this.selected));
    for(const b of this.container.querySelectorAll('[data-shift]'))b.disabled=this.pages<2;
  }
}
