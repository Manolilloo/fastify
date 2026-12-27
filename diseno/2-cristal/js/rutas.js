// RUTAS: ir, volver y recordar por dónde ibas. Cada pantalla es C.PANT.nombre={html(arg),monta(vista,arg),sale()}.
(()=>{
const {$,est,raiz,musica}=App;C.PANT={};
const V=$('#vista');let h=[],i=-1,act=null;
const inp=$('#buscar');
function pinta(o={}){const e=h[i],[k,x]=C.parte(e.r);act?.sale?.();const p=act=C.PANT[k];C.ruta=e.r;C.arg=x;V.dataset.pant=k;V.innerHTML=p.html(x,e);V.scrollTop=0;p.monta?.(V,x,e);if(e.y)V.scrollTop=e.y;C.placas(V);C.marca?.();$('#atras').disabled=i<1;if(k!='buscar'&&inp.value&&document.activeElement!==inp)inp.value='';
 if(o.quieta)return;const q=est.mov=='sutil';V.getAnimations().forEach(a=>a.cancel());if(V.dataset.pinta)for(const c of V.children)c.animate([{opacity:0,transform:q||o.vuelo?'none':'translateY(10px)'},{opacity:1,transform:'none'}],{duration:q?90:240,easing:'cubic-bezier(.16,1,.3,1)'});V.dataset.pinta=1}
/* la portada pulsada viaja hasta la cabecera de la pantalla nueva */
let clon=null;function vuela(de){const im=de?.closest?.('.hoja,.ficha,.cand,.it,.fila')?.querySelector('.clara,.port,.cu');if(!im||est.mov=='sutil')return null;const q=im.getBoundingClientRect();if(!q.width)return null;const n=document.createElement('div');n.style.cssText=`position:fixed;z-index:25;overflow:hidden;pointer-events:none;border-radius:${getComputedStyle(im).borderRadius}`;const g=im.querySelector('img,.sinport');if(!g)return null;n.append(g.cloneNode(true));return()=>{const c=$('.portico .cara',V);if(!c)return;clon?.remove();clon=n;const r=c.getBoundingClientRect();n.style.borderRadius=getComputedStyle(c).borderRadius;n.style.width=r.width+'px';n.style.height=r.height+'px';n.style.left=r.left+'px';n.style.top=r.top+'px';document.body.append(n);c.style.visibility='hidden';const a=n.animate([{transform:`translate(${q.left+q.width/2-r.left-r.width/2}px,${q.top+q.height/2-r.top-r.height/2}px) scale(${Math.max(q.width/r.width,q.height/r.height)})`},{transform:'none'}],{duration:420,easing:'cubic-bezier(.3,1.02,.4,1)'});a.onfinish=a.oncancel=()=>{n.remove();c.style.visibility=''}}}
C.ir=(r,o={})=>{if(r.startsWith('cancion:'))return C.ruta=='buscar'?C.PANT.buscar.entra():C.toca([DATOS.S[r.slice(8)]]);C.cierraMenu?.();if(est.musica)musica(false);if(h[i]?.r==r&&!o.nombra){V.scrollTo({top:0,behavior:est.mov=='sutil'?'auto':'smooth'});return}const v=vuela(o.de);if(h[i])h[i].y=V.scrollTop;if(h[i]?.r!=r){h=h.slice(0,i+1);h.push({r});i++}h[i].nombra=o.nombra;pinta({vuelo:!!v});h[i].nombra=0;v?.();if(document.activeElement===document.body||!document.activeElement)V.focus({preventScroll:true})};
C.atras=()=>{if(est.musica)return musica(false);if(i<1)return C.ir('inicio');h[i].y=V.scrollTop;i--;pinta()};C.adelante=()=>{if(i>=h.length-1)return;h[i].y=V.scrollTop;i++;pinta()};
C.refresca=()=>{if(!act)return;h[i].y=V.scrollTop;pinta({quieta:1})};C.entrada=()=>h[i];C.PANTact=()=>act;
$('#atras').onclick=C.atras;addEventListener('mouseup',e=>{if(e.button==3)C.atras();if(e.button==4)C.adelante()});addEventListener('keydown',e=>{if(e.altKey&&e.key=='ArrowLeft'){e.preventDefault();C.atras()}if(e.altKey&&e.key=='ArrowRight'){e.preventDefault();C.adelante()}});
/* escribir lleva a la búsqueda; vaciar con Escape devuelve a donde estabas */
inp.addEventListener('input',()=>{if(est.musica)musica(false);if(!inp.value&&h[i].r!='buscar')return;if(h[i].r!='buscar')C.ir('buscar');h[i].q=inp.value;C.PANT.buscar.pon(inp.value)});
inp.addEventListener('keydown',e=>{if(e.key=='Escape'){e.stopPropagation();const v=inp.value;inp.value='';if(h[i].r=='buscar'){if(v){h[i].q='';C.PANT.buscar.pon('')}else C.atras()}inp.blur()}if(e.key=='Enter')C.PANT.buscar.entra?.();if(e.key=='ArrowDown'){const f=$('.fila,.hoja .ent,.rec .p',V);if(f){e.preventDefault();f.focus()}}});
$('#borra').onclick=()=>{inp.value='';inp.dispatchEvent(new Event('input'));inp.focus()};
C.busca=q=>{if(h[i].r!='buscar')C.ir('buscar');inp.value=q;h[i].q=q;C.PANT.buscar.pon(q)};
App.HACE.inicio=()=>C.ir('inicio');
})();
