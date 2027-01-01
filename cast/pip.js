import {buildRig} from 'cast/rig.js';
import {RIG_P,getClips} from 'cast/rigavatars.js';
import {RoundedBoxGeometry} from 'three/addons/geometries/RoundedBoxGeometry.js';
async function pip(){
 const id=++version;
 const rig=buildRig(await RIG_P,false),clips=await getClips('r15');
 if(id!==version)return;
 const root=new T.Group();root.name='Pip';
 rig.root.rotation.y=Math.PI;rig.root.position.y=2.35;root.add(rig.root);
 const head=rig.objs.Head,body=rig.objs.UpperTorso;
 const black=0x161923,skin=0x995733,red=0xe12636;
 for(const [n,o] of Object.entries(rig.objs)){
  const m=o.children.find(x=>x.isMesh);
  if(m)m.material.color.set(/Hand|Head/.test(n)?skin:/Foot/.test(n)?0xeeeeea:/Leg|LowerTorso/.test(n)?0x304c37:black);
 }
 function add(o,g,color,x,y,z){
  const m=new T.Mesh(g,new T.MeshStandardMaterial({color,roughness:.63}));o.add(m);m.position.set(x,y,z);return m
 }
 function box(o,w,h,d,col,x,y,z,r=.01){return add(o,new RoundedBoxGeometry(w,h,d,3,r),col,x,y,z)}
const cap=new T.Group(),shades=new T.Group();cap.name='Cap';shades.name='Shades';head.add(cap,shades);
 for(const side of [-1,1])add(head,new T.SphereGeometry(.052,16,12),0x211918,side*.194,.038,-.573).scale.set(.87,1.38,.6);
 clips.remove={length:4};
 add(cap,new T.SphereGeometry(.676,40,15,0,Math.PI*2,0,Math.PI*.52),red,0,.32,0).scale.y=.77;
 add(cap,new T.SphereGeometry(1,36,16),red,0,.302,-.55).scale.set(.66,.055,.598);
 box(cap,.20,.20,.022,0xffffff,0,.525,-.63).rotation.z=.25;
 box(cap,.085,.085,.031,red,0,.525,-.639).rotation.z=.25;
 for(const s of [-1,1]){
  box(shades,.52,.28,.092,0x090b11,s*.278,.038,-.56,.045).rotation.y=-s*.46;
  box(shades,.05,.064,.65,black,s*.58,.066,-.195);
  box(shades,.11,.02,.012,0x57647a,s*.26,.105,-.625).rotation.z=-.18;
 }
 box(shades,.16,.065,.09,black,0,.07,-.621);
 add(head,new T.TorusGeometry(.155,.021,10,30,Math.PI*.79),0x261510,0,-.095,-.604).rotation.z=Math.PI*1.105;
 box(body,.042,1.48,.02,0xa2a6ac,0,0,-.511);
 box(body,.18,.18,.025,0xed263d,-.52,.31,-.514).rotation.z=.22;
 box(body,.074,.074,.03,black,-.52,.31,-.524).rotation.z=.22;
 for(const s of [-1,1])box(body,.37,.04,.028,0x42454d,s*.53,-.45,-.514).rotation.z=s*.41;
 install({cap,shades,root,rig,clips,isRig:true,r15:true});
 $('nickname').value='Pip-R15';$('uid').value='';$('items').value='48474313, 607785314, 144076760, 113649029902559';
 $('motion').value='idle';
 msg('Pip • original R15 rig with a stylized preview. Studio script uses the four catalog IDs. Appearance edits and Apply items switch to the blocky builder.');
}
$('pip').onclick=pip;pip();
function accessories(){
 if(!c.cap)return;
 c.cap.visible=$('capToggle').checked;c.shades.visible=$('shadeToggle').checked;
}
for(const k of ['capToggle','shadeToggle'])$(k).onchange=accessories;
