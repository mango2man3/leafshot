import * as T from 'three';
import {GLTFExporter} from 'exporter';
import {PRESETS,makeCharacter,randomSpec} from 'cast/characters.js';
import {EXPRESSION_NAMES} from 'cast/faces.js';
import {REST,BASES,ACTIONS,blend,applyPose} from 'cast/poses.js';
import {loadRigAvatar} from 'cast/rigavatars.js';
import {sample} from 'cast/anim.js';
const $=id=>document.getElementById(id),msg=s=>$('msg').textContent=s;
const canvas=document.querySelector('canvas'),renderer=new T.WebGLRenderer({canvas,antialias:true,alpha:true});
renderer.setPixelRatio(Math.min(2,devicePixelRatio));
const world=new T.Scene(),cam=new T.PerspectiveCamera(33,1,.1,60),turn=new T.Group();
world.add(turn,new T.HemisphereLight(0xfffaff,0xb3d6da,2));
const sun=new T.DirectionalLight(0xfff5df,2.15);sun.position.set(4,7,5);world.add(sun);
const base=new T.Mesh(new T.CylinderGeometry(2.6,2.55,.2,80),new T.MeshStandardMaterial({color:0x415955}));base.position.y=-.12;world.add(base);
const ring=new T.Mesh(new T.TorusGeometry(2.46,.016,8,80),new T.MeshBasicMaterial({color:0xc6fa82}));ring.rotation.x=Math.PI/2;world.add(ring);
turn.rotation.y=-.32;
let drag;canvas.onpointerdown=e=>{drag=e.clientX;canvas.setPointerCapture(e.pointerId)};
canvas.onpointermove=e=>{if(drag!=null){turn.rotation.y+=(e.clientX-drag)*.014;drag=e.clientX}};
canvas.onlostpointercapture=()=>drag=null;
function options(el,names){el.replaceChildren(...names.map(n=>new Option(n||'none',n)))}
options($('preset'),Object.keys(PRESETS));
const fields={expr:EXPRESSION_NAMES,shirtDesign:'plain stripe stripes star heart hoodie overalls suit coat police chef tie skull number:7',hair:' short spiky bob pony long buns bun afro mohawk',hat:' cap cap_back beanie top fedora hard crown chef police cowboy party bunny',sleeves:'long short none',bottom:'pants shorts skirt',skin:'#f5cd30',shirt:'#2b7bf0',pants:'#2b4fb8',accent:'#ffffff',shoes:'#f2f2f2',hatColor:'#ef4646',hairColor:'#502916'};
let spec,c,gear={},paused=false,clock=0,previous=0,version=0;
for(const [k,v] of Object.entries(fields)){
 const color=typeof v==='string'&&v.startsWith('#'),e=document.createElement(color?'input':'select'),label=document.createElement('label');
 label.textContent=({expr:'face',shirtDesign:'shirt print',hairColor:'hair color',hatColor:'hat color'})[k]||k;
 if(color)e.type='color';else options(e,Array.isArray(v)?v:v.split(' '));
 e.id=k;label.append(e);$('fields').append(label);
 e.onchange=()=>{spec[k]=e.value;if(['hat','hair'].includes(k))delete gear.hat;if(['shirtDesign','shirt','sleeves'].includes(k))delete gear.ShirtTemplate;if(['pants','bottom'].includes(k))delete gear.PantsTemplate;if(k==='expr')delete gear.Texture;build()};
}
const lengths={idle:3,walk:2/1.7,run:4/2.8,wave:2,dance:Math.PI/2,sit:2};
function install(next){
 if(c){turn.remove(c.root);c.root.traverse(o=>{if(o.isMesh){o.geometry.dispose();o.material.map?.dispose();o.material.dispose()}})}
 c=next;c.shadow?.removeFromParent();
 turn.add(c.root);
 for(const key of ['body','hips','upper','neck','armL','armR','legL','legR'])if(c[key]&&!c[key].name)c[key].name=key;
 c.root.traverse(o=>{delete o.userData.hand});
 const old=$('motion').value;
 options($('motion'),Object.keys(c.isRig?c.clips:lengths));
 if([...$('motion').options].some(e=>e.value===old))$('motion').value=old;
 $('tag').textContent=c.isRig?(c.r15?'R15':'R6'):'BLOCKY  /  '+Object.keys(gear).length+' ITEMS';
 clock=0;
}
function build(){
 for(const [k,v] of Object.entries(fields)){
 const el=$(k),val=spec[k]??(el.type==='color'?v:el.options[0].value);
 if(el.options&&![...el.options].some(o=>o.value===val))el.add(new Option(val,val));el.value=val;
 }
 const o={...spec};
 if(gear.hat)o.hat=o.hair='';
 if(gear.ShirtTemplate){o.shirtDesign='plain';o.sleeves='long';o.shirt=o.skin}
 if(gear.PantsTemplate){o.bottom='pants';o.pants=o.skin}
 const actor=makeCharacter(o,'Cast');
 for(const g of Object.values(gear))dress(actor,g);
 install(actor);
}
function reset(o){version++;spec={skin:'#f5cd30',...o};gear={};$('items').value=$('uid').value='';build()}
$('preset').onchange=()=>reset(PRESETS[$('preset').value]);
$('random').onclick=()=>reset(randomSpec(Math.random()*1e8|0));
function duration(name){return c.isRig?c.clips[name].length||1:lengths[name]}
function pose(name,t){
 if(c.isRig){
 if(c.cap){
 accessories();
 const ease=x=>{x=Math.max(0,Math.min(1,x));return x*x*(3-2*x)};
 const u=name==='remove'?ease((t-.5)/.8):0,v=name==='remove'?ease((t-1.65)/.75):0;
 c.cap.position.set(-2*u,1.7*u+Math.sin(u*Math.PI)*.68,0);c.cap.rotation.z=u*1.4;
 c.shades.position.set(1.85*v,-.6*v,-1.15*ease(v*3));c.shades.rotation.z=-v*.7;
 }
 c.rig.applyPose(sample(c.clips[name==='remove'?'idle':name],t));
 for(const o of Object.values(c.rig.objs))if(!o.matrixAutoUpdate)o.matrix.decompose(o.position,o.quaternion,o.scale);
 }else{
 const p=blend(REST(),(BASES[name]||BASES.idle)(t,0),1);
 if(ACTIONS[name]&&!BASES[name])blend(p,ACTIONS[name](t,t/duration(name),{}),name==='wave'?Math.min(1,t*5,(2-t)*5):1);
 applyPose(c,p);
 }}
function frame(ms){
 const w=canvas.clientWidth,h=canvas.clientHeight;
 if(cam.aspect!==w/h||canvas.height!==Math.floor(h*renderer.getPixelRatio())){renderer.setSize(w,h,false);cam.aspect=w/h;cam.updateProjectionMatrix()}
 cam.position.set(0,3.85,Math.max(12.4,9/cam.aspect));cam.lookAt(0,2.8,0);
 if(!paused)clock+=Math.min(.08,(ms-previous)/1000);previous=ms;
 const n=$('motion').value;pose(n,clock%duration(n));renderer.render(world,cam);requestAnimationFrame(frame)
}
$('pause').onclick=()=>{$('pause').textContent=(paused=!paused)?'Play':'Pause'};
$('motion').onchange=()=>clock=0;
function clips(){
 const nodes=[];c.root.traverse(o=>{if(!o.isMesh&&o.visible)nodes.push(o)});
 return [...$('motion').options].map(({value:n})=>{
 const d=duration(n),count=Math.ceil(d*30),times=[],tracks=[];
 const samples=nodes.map(()=>[[],[]]);
 for(let i=0;i<=count;i++){
 const t=d*i/count;times.push(t);pose(n,t);
 nodes.forEach((o,j)=>{samples[j][0].push(...o.position.toArray());samples[j][1].push(...o.quaternion.toArray())});
 }
 nodes.forEach((o,j)=>samples[j].forEach((v,k)=>{
 const size=k?4:3;
 if(v.some((x,i)=>Math.abs(x-v[i%size])>1e-6)||v.some((x,i)=>i<size&&Math.abs(x-o[k?'quaternion':'position'].toArray()[i])>1e-6)||o!==c.root)
 tracks.push(new (k?T.QuaternionKeyframeTrack:T.VectorKeyframeTrack)(o.uuid+(k?'.quaternion':'.position'),times,v));
 }));
 return new T.AnimationClip(n,d,tracks);
 })
}
function name(){return $('nickname').value.replace(/[^a-zA-Z0-9_-]/g,'')||'Cast'}
function save(data,ext){
 const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([data],{type:'application/octet-stream'}));a.download=name()+ext;a.click();setTimeout(()=>URL.revokeObjectURL(a.href),30000)
}
$('save').onclick=async()=>{
 $('save').disabled=true;
 try{const animations=clips();pose('idle',0);
 const glb=await new GLTFExporter().parseAsync(c.root,{binary:true,animations,trs:true,onlyVisible:true});
 save(glb,'.glb');msg('Saved '+name()+'.glb with '+animations.length+' clips. Save scene to match.')}
 catch(e){msg(e.message);console.error(e)}finally{$('save').disabled=false}
};
$('scene').onclick=()=>save(JSON.stringify({width:960,height:720,fps:30,seconds:4,materials:['t0'],sky:[.13,.23,.28],groups:[{boxes:[[[-4,-.55,-4],[8,.5,8],0]]}],models:[{file:name()+'.glb',clip:$('motion').value,scale:.37,loop:$('motion').value!=='remove',position:[[0,0,0,0]],rotation:[[0,0,-20,0],[4,0,20,0]]}],camera:[[0,0,1.72,4.15]],target:[[0,0,1.26,0]]},null,2),'.json');
$('recipe').onclick=()=>c.isRig?msg('Keep the original ZIP to edit this avatar.'):save(JSON.stringify({spec,ids:$('items').value,user:$('uid').value}),'.look.json');
$('load').onchange=async e=>{try{const x=JSON.parse(await e.target.files[0].text());if(!x.spec||typeof x.spec!=='object')throw Error('Invalid look');reset(x.spec);$('uid').value=x.user||'';$('items').value=x.ids||'';if(x.ids)await wear()}catch(e){msg(e.message)}};
$('avatar').onchange=async e=>{
 const f=e.target.files[0];if(!f)return;
 const url=URL.createObjectURL(f),v=++version;
 try{const a=await loadRigAvatar({zip:url},'Cast','');if(v===version){install(a);msg('Imported '+f.name+'. Editing appearance switches to the blocky builder.')}}
 catch(e){msg(e.message)}finally{URL.revokeObjectURL(url);e.target.value=''}
};
function dress(a,g){
 const tex=new T.Texture(g.image);tex.colorSpace=T.SRGBColorSpace;tex.needsUpdate=true;
 const material=new T.MeshStandardMaterial({map:tex,alphaTest:.35,side:T.DoubleSide});
 if(g.kind==='hat'){
 const geo=new T.BufferGeometry();geo.setAttribute('position',new T.Float32BufferAttribute(g.points.flat(),3));geo.setAttribute('uv',new T.Float32BufferAttribute(g.uv.flat(),2));geo.computeVertexNormals();geo.center();geo.computeBoundingBox();
 const mesh=new T.Mesh(geo,material);mesh.scale.setScalar(1.55/geo.boundingBox.getSize(new T.Vector3()).x);mesh.rotation.y=Math.PI;mesh.position.y=1.14;a.neck.add(mesh);return
 }
 if(g.kind==='Texture'){a.face.material=material;return}
 if(g.kind==='Graphic'){const m=new T.Mesh(new T.PlaneGeometry(1.7,1.7),material);m.position.set(0,1,.515);a.upper.add(m);return}
 function wrap(parent,y,width,rects){
 const geo=new T.BoxGeometry(width+.009,2.009,1.009),uv=geo.attributes.uv;
 rects.forEach(([x,y,w,h],i)=>{for(let k=0;k<4;k++)uv.setXY(i*4+k,(x+k%2*w)/585,1-(y+(k>>1)*h)/559)});
 const m=new T.Mesh(geo,material);m.position.y=y;parent.add(m)
 }
 const shirt=g.kind==='ShirtTemplate';
 if(shirt)wrap(a.upper,1,2,[[361,74,64,128],[165,74,64,128],[231,8,128,64],[231,204,128,64],[231,74,128,128],[427,74,128,128]]);
 for(const left of [false,true]){
 const x=left?308:217,rect=i=>[i,355,64,128];
 wrap(a[(shirt?'arm':'leg')+(left?'L':'R')],shirt?-.85:-1,1,[rect(left?374:19),rect(left?506:151),[x,289,64,64],[x,485,64,64],rect(x),rect(left?440:85)])
 }}
const online=location.protocol.startsWith('http');
const hint=online?'Enter a user or classic catalog ID.':'Offline mode • use the built-in looks or open server.py for live IDs.';
async function api(kind,id){
 if(!/^[1-9]\d{0,17}$/.test(id))throw Error('Enter a numeric ID');
 const x=await (await fetch('/'+kind+'/'+id)).json();if(x.error)throw Error(x.error);return x
}
const local={'607702162':{hat:'cap',hatColor:'#232327'},'607785314':{shirtDesign:'hoodie',shirt:'#272c31'},'301811432':{pants:'#437198'},'1080951':{hat:'hard',hatColor:'#ffc634'},'48474313':{hat:'cap',hatColor:'#e62731'},'1078202':{hat:'crown',hatColor:'#343440'}};
const list=()=>$('items').value.trim().split(/[,\s]+/).filter(Boolean);
async function wear(note=''){
 const v=++version,ids=list(),next={},errors=[];
 if(ids.length>12||ids.some(i=>!/^\d{1,18}$/.test(i)))return msg('Use up to 12 numeric item IDs.');
 msg('Fitting items…');
 const results=await Promise.all(ids.map(async i=>{
 try{if(!online)throw Error('offline');const g=await api('item',i);g.image=new Image();g.image.src=g.img;await g.image.decode();return g}
 catch(e){return {error:e.message}}
 }));
 if(v!==version)return;
 results.forEach((g,j)=>{const i=ids[j];if(g.error){if(local[i]){Object.assign(spec,local[i]);errors.push(i+' uses a local approximation')}else errors.push(i+' skipped ('+g.error+')')}else next[g.kind]=g});
 gear=next;build();msg(note+Object.keys(gear).length+' public items fitted. '+errors.join(' · ')+(online?'':' '+hint));
}
$('wear').onclick=()=>wear();
async function lookup(){
 const id=$('uid').value.trim(),v=++version;
 if(!online&&!['1','156'].includes(id))return msg(hint+' You can also create a Studio script.');
 try{
 msg('Reading public outfit…');
 const u=online?await api('user',id):{colors:id==='1'?{headColorId:194,torsoColorId:23,leftLegColorId:102}:{headColorId:226,torsoColorId:1017,leftLegColorId:26},assets:(id==='1'?['607702162','607785314','301811432']:['1080951']).map(id=>({type:'Hat',id}))};
 if(version!==v)return;
 const colors={194:'#a3a2a5',23:'#0d69ac',102:'#6e99ca',226:'#fdea8d',1017:'#ffaf00',26:'#1b2a35',24:'#f5cd30',1:'#f2f3f3',18:'#cc8e69',21:'#c4281c',1001:'#ffffff',1003:'#111111',5:'#d7c59a'};
 spec={skin:colors[u.colors.headColorId]||'#f5cd30',shirt:colors[u.colors.torsoColorId]||'#1476ad',pants:colors[u.colors.leftLegColorId]||'#2c3c51'};
 const entries=u.assets.filter(x=>['Hat','Shirt','Pants','Face','TShirt','HairAccessory'].includes(x.type));
 $('items').value=entries.slice(0,12).map(x=>x.id).join(', ');
 await wear('Blocky adaptation • '+(u.assets.length-Math.min(entries.length,12))+' nonclassic or extra entries omitted. ');
 }catch(e){msg(e.message)}
}
$('lookup').onclick=lookup;
for(const [key,id] of [['sample','1'],['worker','156']])$(key).onclick=()=>{$('uid').value=id;lookup()};
$('studio').onclick=()=>{
 const user=$('uid').value.trim()||'0',ids=list();
 if([user,...ids].some(i=>!/^\d{1,16}$/.test(i))||ids.length>12)return msg('Check numeric IDs.');
 save(`-- Run in the Studio command bar while editing. Only creates a selected model.
local P=game:GetService("Players")
local M=game:GetService("MarketplaceService")
local user=${user}
local d=user>0 and P:GetHumanoidDescriptionFromUserIdAsync(user) or Instance.new("HumanoidDescription")
${c.cap && user==="0" ? "d.Face = 144075659 -- Roblox Smile" : ""}
local props={[2]="GraphicTShirt",[8]="HatAccessory",[11]="Shirt",[12]="Pants",[18]="Face",[41]="HairAccessory",[42]="FaceAccessory",[43]="NeckAccessory",[44]="ShouldersAccessory",[45]="FrontAccessory",[46]="BackAccessory",[47]="WaistAccessory"}
local slots={}
for _,id in ipairs({${ids.join(',')}}) do
 local ok,info=pcall(function() return M:GetProductInfoAsync(id,Enum.InfoType.Asset) end)
 local key=ok and props[info.AssetTypeId]
 if key then
  if key:find("Accessory") then slots[key]=slots[key] and slots[key]..","..id or tostring(id) else d[key]=id end
 else warn("Skipped item",id) end
end
for k,v in pairs(slots) do d[k]=v end
local model=P:CreateHumanoidModelFromDescriptionAsync(d,Enum.HumanoidRigType.R15)
model.Name="${name()}"
model.Parent=workspace
model:PivotTo(CFrame.new(0,4,0))
game:GetService("Selection"):Set({model})
`,'.lua');msg('Run in Studio’s command bar. Export the selection as OBJ, zip it with its materials and images, then open the ZIP here.')
};
reset(PRESETS.kid);msg(hint);requestAnimationFrame(frame);
