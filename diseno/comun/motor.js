// Piezas comunes a los tres estilos: reloj, muelles, portada viajera, panel, teclado, letra y buscador.
// El reloj solo corre si algo suena o algo se está moviendo: en pausa, cero fotogramas.
(()=>{
const raiz=document.documentElement,$=(q,e=document)=>e.querySelector(q),$$=(q,e=document)=>[...e.querySelectorAll(q)];
const {S,CANCIONES,LISTAS,img,color,mmss}=DATOS;
const guarda=(k,v)=>{try{localStorage.setItem('mp-'+k,v)}catch{}},lee=(k,d)=>{try{return localStorage.getItem('mp-'+k)??d}catch{return d}};
const oy={};const on=(e,f)=>{(oy[e]??=[]).push(f)},di=(e,x)=>(oy[e]||[]).forEach(f=>f(x));
const par=new URLSearchParams(location.search);
const quieto=matchMedia('(prefers-reduced-motion: reduce)');
const est={cola:['acuario','persiana','nube','faro','cerezo','marea','moire','maqueta','bokeh','clavel','prisma','eclipse'],i:0,son:par.get('son')!=='0',p0:+(par.get('t')||31),t0:performance.now(),vol:.7,mudo:false,azar:false,rep:'off',gusta:new Set(['acuario','persiana','bokeh']),letra:par.get('letra')||lee('letra','una'),musica:false,mov:'equilibrado'};
/* ---- movimiento ---- */
const mov=()=>est.mov;
function ponMov(m){est.mov=m;raiz.dataset.mov=m;guarda('mov',m);di('mov')}
const consumo=on=>{raiz.toggleAttribute('data-ahorro',on);guarda('ahorro',on?1:'')};
/* ---- un solo bucle ---- */
let pide=0,ult=0;const vivos=new Set(),cuadro=[];
function paso(t){pide=0;const dt=Math.min(.032,(t-ult)/1000||.016);ult=t;for(const m of [...vivos])if(!m._(dt))vivos.delete(m);const p=pos();for(const f of cuadro)f(p,dt);if(est.son&&p>=cancion().dur){est.rep=='one'?saltar(0):sig()}if((est.son&&!document.hidden)||vivos.size)despierta()}
const despierta=()=>{if(!pide){pide=requestAnimationFrame(paso)}};
/* Muelle con respuesta (s) y amortiguación; se puede redirigir a mitad conservando la velocidad */
function muelle(v,al,{resp=.42,amor=1}={}){const m={v,meta:v,vel:0,resp,amor,_(dt){const w=2*Math.PI/m.resp,n=4,h=dt/n;for(let i=0;i<n;i++){const a=-w*w*(m.v-m.meta)-2*m.amor*w*m.vel;m.vel+=a*h;m.v+=m.vel*h}const fin=Math.abs(m.v-m.meta)<m.eps&&Math.abs(m.vel)<m.eps*12;if(fin){m.v=m.meta;m.vel=0}al(m.v);return!fin},eps:.0008,
a(x,o={}){m.meta=x;if(o.vel!=null)m.vel=o.vel;if(o.ya||est.mov=='sutil'){m.v=x;m.vel=0;vivos.delete(m);al(x);return}if(m.v===x&&!m.vel){al(x);return}ult||(ult=performance.now());vivos.add(m);despierta()}};return m}
/* ---- reproducción simulada ---- */
const cancion=()=>S[est.cola[est.i]];
const pos=()=>Math.min(cancion().dur,est.son?est.p0+(performance.now()-est.t0)/1000:est.p0);
function saltar(t){est.p0=Math.max(0,Math.min(cancion().dur-.05,t));est.t0=performance.now();di('salto');despierta()}
function toggle(v){const s=v??!est.son;est.p0=pos();est.t0=performance.now();est.son=s;raiz.dataset.son=s?1:0;di('estado');despierta()}
function poner(){est.p0=0;est.t0=performance.now();di('cancion');di('salto');despierta()}
function tocar(id,cola){if(cola)est.cola=cola.slice();let i=est.cola.indexOf(id);if(i<0){est.cola.splice(est.i+1,0,id);i=est.i+1}est.i=i;est.son=true;raiz.dataset.son=1;poner();di('estado')}
function sig(){est.i=est.azar?Math.floor(Math.random()*est.cola.length):(est.i+1)%est.cola.length;poner()}
function ant(){if(pos()>4)return saltar(0);est.i=(est.i-1+est.cola.length)%est.cola.length;poner()}
function gusta(id=cancion().id){est.gusta.has(id)?est.gusta.delete(id):est.gusta.add(id);di('estado')}
/* ---- color: los tonos salen de la portada; la claridad la fija cada estilo, así siempre se lee ---- */
function tema(c,el=raiz){el.style.setProperty('--h',c.h);el.style.setProperty('--h2',c.h2);el.style.setProperty('--c',Math.min(1,c.c/.13).toFixed(2));el.style.setProperty('--c2',Math.min(1,c.c2/.13).toFixed(2))}
/* ---- iconos: trazo propio y único ---- */
const I={play:'<path d="M7.5 4.8v14.4c0 .7.8 1.2 1.4.8l11-7.2a1 1 0 0 0 0-1.6l-11-7.2c-.6-.4-1.4 0-1.4.8Z" fill="currentColor" stroke="none"/>',pausa:'<rect x="6" y="4.5" width="4.2" height="15" rx="1.2" fill="currentColor" stroke="none"/><rect x="13.8" y="4.5" width="4.2" height="15" rx="1.2" fill="currentColor" stroke="none"/>',
sig:'<path d="M5 6.2v11.6c0 .7.7 1.1 1.3.7l8.4-5.8a.9.9 0 0 0 0-1.4L6.3 5.5c-.6-.4-1.3 0-1.3.7Z" fill="currentColor" stroke="none"/><path d="M18.5 5.5v13" stroke-width="2.4"/>',ant:'<path d="M19 6.2v11.6c0 .7-.7 1.1-1.3.7l-8.4-5.8a.9.9 0 0 1 0-1.4l8.4-5.8c.6-.4 1.3 0 1.3.7Z" fill="currentColor" stroke="none"/><path d="M5.5 5.5v13" stroke-width="2.4"/>',
cor:'<path d="M12 19.5S4 14.8 4 9.3A4.3 4.3 0 0 1 12 7a4.3 4.3 0 0 1 8 2.3c0 5.5-8 10.2-8 10.2Z"/>',azar:'<path d="M4 7h2.5c4.5 0 6 10 10.500 10H20M4 17h2.500c1.500 0 2.700-1.100 3.700-2.600M13.200 9.700C14.200 8.100 15.400 7 17 7h3M17.500 4.500 20 7l-2.500 2.500M17.500 14.500 20 17l-2.500 2.500"/>',rep:'<path d="M17 4.500 19.500 7 17 9.500M19.500 7H8a4 4 0 0 0-4 4v1M7 19.500 4.500 17 7 14.500M4.500 17H16a4 4 0 0 0 4-4v-1"/>',
vol:'<path d="M4 9.500v5h3.500l4.500 4v-13l-4.500 4H4Z"/><path d="M15.500 9a4.200 4.200 0 0 1 0 6M18 6.500a7.800 7.800 0 0 1 0 11"/>',mudo:'<path d="M4 9.500v5h3.500l4.500 4v-13l-4.500 4H4ZM16 9.500l5 5M21 9.500l-5 5"/>',lupa:'<circle cx="10.800" cy="10.800" r="6.300"/><path d="m15.500 15.500 4.500 4.500"/>',baja:'<path d="m6 9.500 6 6 6-6"/>',
fija:'<path d="M9 4h6M10 4v6l-3 3.500h10L14 10V4M12 13.500V20"/>',oculta:'<path d="M4 5v14M20 12H9M13 8l-4 4 4 4"/>',casa:'<path d="M4 11.500 12 5l8 6.500V19a1 1 0 0 1-1 1h-4.500v-5.500h-5V20H5a1 1 0 0 1-1-1v-7.500Z"/>',
l0:'<rect x="5" y="5" width="14" height="14" rx="2"/>',l1:'<rect x="6.500" y="3.500" width="11" height="11" rx="2"/><path d="M5 19h14"/>',l2:'<path d="M4 6h10M4 10.700h16M4 15.300h13M4 20h8"/>',x:'<path d="m6 6 12 12M18 6 6 18"/>',prueba:'<path d="M9 4h6M10 4v5.500L5.200 18a1.400 1.400 0 0 0 1.200 2h11.200a1.400 1.400 0 0 0 1.200-2L14 9.500V4M7.500 15h9"/>'};
const ic=n=>`<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${I[n]}</svg>`;
const esc=s=>String(s).replace(/[&<>"]/g,k=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[k]));
/* Portada, o su rótulo si no tiene */
function cara(s,peq){return s.p?`<img src="${img(s,peq)}" alt="" draggable="false" decoding="async">`:`<span class="sinport" aria-hidden="true"><b>${esc(s.t.replace(/\(.*/,'').trim().split(' ').map((w,i,a)=>a.length>1&&i==a.length-1&&/^\d+$/.test(w)?w:w[0]).join(''))}</b></span>`}
/* ---- portada viajera: una sola pieza entre el hueco de la barra y el de la pantalla de música ---- */
function viajera(el,{barra,grande,ancla=640,alPaso}){const B={},G={},gm={};let p=0;const pinta=()=>{const k=p,x=B.x+(gm.x.v-B.x)*k,y=B.y+(gm.y.v-B.y)*k,w=B.w+(gm.w.v-B.w)*k,r=B.r+(gm.r.v-B.r)*k,e=w/ancla;el.style.transform=`translate3d(${x}px,${y}px,0) scale(${e})`;el.style.borderRadius=r/e+'px'};
for(const k of 'xywr')gm[k]=muelle(0,()=>pinta(),{resp:.5});
for(const k of 'xyw')gm[k].eps=.05;
const mide=(e,o)=>{const q=e.getBoundingClientRect();o.x=q.left;o.y=q.top;o.w=q.width;o.r=parseFloat(getComputedStyle(e).borderTopLeftRadius)||0};
const medir=(ya)=>{mide(barra,B);mide(grande,G);for(const k of 'xywr')gm[k].a(G[k],{ya});pinta()};
const m=muelle(0,v=>{p=v;pinta();alPaso?.(v)},{resp:.46});
new ResizeObserver(()=>medir(true)).observe(document.body);
return{m,medir,G,B}}
/* ---- pantalla de música: un número de 0 a 1 mueve todo; la barra se puede arrastrar ---- */
let mus=null;
function musica(v,o={}){est.musica=v;raiz.dataset.musica=v?1:0;mus?.m.a(v?1:0,o);di('musica');if(!v&&document.activeElement?.closest?.('#musica'))$('#abre')?.focus({preventScroll:true})}
function usaMusica(vj,asa){mus=vj;if(!asa)return;let y0,h,mv=false,his=[];
asa.addEventListener('pointerdown',e=>{if(e.button||e.target.closest('button,input,[data-noarrastra]'))return;y0=e.clientY;h=innerHeight*.72;mv=false;his=[[e.timeStamp,e.clientY]];const v0=vj.m.v;asa.setPointerCapture(e.pointerId);
const mueve=e=>{const d=y0-e.clientY;if(!mv&&Math.abs(d)<7)return;mv=true;his.push([e.timeStamp,e.clientY]);if(his.length>5)his.shift();let v=v0+d/h;if(v<0)v=v*.25;if(v>1)v=1+(v-1)*.25;raiz.dataset.arrastra=1;vj.m.meta=v;vj.m.v=v;vj.m.vel=0;vj.m.a(v,{ya:true})};
const suelta=e=>{asa.removeEventListener('pointermove',mueve);asa.removeEventListener('pointerup',suelta);asa.removeEventListener('pointercancel',suelta);delete raiz.dataset.arrastra;if(!mv){if(e.type=='pointerup')musica(!est.musica);return}const a=his[0],b=his.at(-1),vel=-(b[1]-a[1])/Math.max(1,b[0]-a[0])*1000/h;const fin=vj.m.v+vel*.18;musica(fin>.5,{vel})};
asa.addEventListener('pointermove',mueve);asa.addEventListener('pointerup',suelta);asa.addEventListener('pointercancel',suelta)})}
const LETRAS=['nada','una','toda'];
function ponLetra(l){est.letra=l;raiz.dataset.letra=l;guarda('letra',l);di('letra');mus?.medir()}
/* ---- letra ---- */
function lineaHTML(l,L){return l.w.map((w,i)=>{const b=w.piezas.map(p=>p.r?`<ruby>${p.b}<rt>${p.r}</rt></ruby>`:esc(p.b)).join('');return`<span class="pal" data-i="${i}" lang="${L.idioma}"><span class="tx">${b}</span>${L.idioma=='ja'&&w.lat?`<span class="lat" lang="ja-Latn">${esc(w.lat)}</span>`:''}</span>`}).join(L.idioma=='ja'?'':' ')+(L.idioma=='ko'&&l.lat?`<span class="lat" lang="ko-Latn">${esc(l.lat)}</span>`:'')}
/* Índice de la línea que suena: -1 antes de empezar */
function indice(L,p){let a=-1;for(let i=0;i<L.l.length;i++)if(L.l[i].t0-.12<=p)a=i;else break;return a}
/* Avisa solo al cambiar de línea; el relleno por palabra va aparte y solo si el dato existe */
function sigueLetra({linea,relleno}){let ul=-2,uc=null;const f=p=>{const s=cancion(),L=s.L;if(!L||L.sync=='none'){if(uc!==s.id){uc=s.id;ul=-2;linea?.(-1,L,s)}return}const i=indice(L,p);if(i!==ul||uc!==s.id){ul=i;uc=s.id;linea?.(i,L,s)}if(L.sync=='word'&&i>=0&&!raiz.hasAttribute('data-ahorro')){const l=L.l[i];relleno?.(l.w.map(w=>Math.max(0,Math.min(1,(p-w.t0)/(w.t1-w.t0)))),i,L)}};cuadro.push(f);const otra=()=>{ul=-2;uc=null;despierta()};on('salto',()=>{ul=-2});on('letra',otra);return{f,otra}}
/* ---- deslizador accesible (progreso y volumen) ---- */
function desliza(el,{lee:le,pon,texto,paso=.02,previa}){el.tabIndex=0;el.setAttribute('role','slider');el.setAttribute('aria-valuemin',0);el.setAttribute('aria-valuemax',100);el.dataset.noarrastra='';const dice=()=>{el.setAttribute('aria-valuenow',Math.round(le()*100));if(texto)el.setAttribute('aria-valuetext',texto())};dice();
const v=e=>{const q=el.getBoundingClientRect();return Math.max(0,Math.min(1,(e.clientX-q.left)/q.width))};
el.addEventListener('pointerdown',e=>{if(e.button)return;e.stopPropagation();el.setPointerCapture(e.pointerId);el.dataset.agarra=1;pon(v(e));dice()});el.addEventListener('pointermove',e=>{if(el.dataset.agarra){pon(v(e));dice()}previa?.(v(e))});const fin=()=>{delete el.dataset.agarra};el.addEventListener('pointerup',fin);el.addEventListener('pointercancel',fin);
el.addEventListener('keydown',e=>{const d={ArrowRight:paso,ArrowUp:paso,ArrowLeft:-paso,ArrowDown:-paso}[e.key];if(d){e.preventDefault();e.stopPropagation();pon(Math.max(0,Math.min(1,le()+d)));dice()}});return dice}
/* ---- panel lateral ---- */
function panel(el){let tm;const st=v=>{raiz.dataset.panel=v;di('panel',v)};let base=lee('panel','tira');if(!['tira','fijo','oculto'].includes(base))base='tira';st(base);
const abre=ms=>{clearTimeout(tm);tm=setTimeout(()=>{if(raiz.dataset.panel=='tira'||raiz.dataset.panel=='oculto')st('abierto')},ms)};const cierra=ms=>{clearTimeout(tm);tm=setTimeout(()=>{if(raiz.dataset.panel=='abierto'&&!el.contains(document.activeElement?.matches(':focus-visible')?document.activeElement:null))st(base)},ms)};
el.addEventListener('pointerenter',e=>{if(e.pointerType!='touch'&&!raiz.dataset.arrastra)abre(130)});el.addEventListener('pointerleave',()=>cierra(240));
el.addEventListener('focusin',e=>{if(e.target.matches(':focus-visible'))abre(0)});el.addEventListener('focusout',()=>cierra(60));
const pon=b=>{base=b;guarda('panel',b);clearTimeout(tm);st(b)};
el.addEventListener('click',e=>{if(e.target.closest('[data-fija]'))pon(base=='fijo'?'tira':'fijo');if(e.target.closest('[data-oculta]')){e.target.blur?.();document.activeElement?.blur();pon(base=='oculto'?'tira':'oculto')}});
el.addEventListener('keydown',e=>{if(e.key=='ArrowDown'||e.key=='ArrowUp'){e.preventDefault();const f=$$('button',el),i=f.indexOf(document.activeElement);f[(i+(e.key=='ArrowDown'?1:-1)+f.length)%f.length].focus()}if(e.key=='Escape'){e.stopPropagation();document.activeElement.blur();st(base)}});
return{pon,base:()=>base,alterna:()=>pon(base=='fijo'?'tira':'fijo'),oculta:()=>pon(base=='oculto'?'tira':'oculto')}}
/* ---- buscar: escribir en cualquier sitio ya busca ---- */
const norm=s=>s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'');
function busca(q){q=norm(q.trim());if(!q)return null;const v=q.split(/\s+/);const en=t=>{t=norm(t);return v.every(k=>t.includes(k))};const alias={nube:'hikari no niwa lo de la nube',nube2:'hikari no niwa',prisma:'yuri jeongwon',cerezo:'haru munui',acuario:'minami denpa',acuario2:'minami denpa'};return{c:CANCIONES.filter(s=>en([s.t,s.a,s.al,s.lect,alias[s.id]].join(' '))),l:LISTAS.filter(l=>en(l.n+' '+(l.lect||'')))}}
function buscador(inp,pinta){const f=()=>{const r=busca(inp.value);raiz.dataset.busca=inp.value.trim()?1:0;if(r&&est.musica)musica(false);pinta(r,inp.value)};inp.addEventListener('input',f);inp.addEventListener('keydown',e=>{if(e.key=='Escape'){e.stopPropagation();inp.value='';f();inp.blur()}if(e.key=='Enter'){const r=busca(inp.value);if(r?.c[0])tocar(r.c[0].id)}});return{pon(q){inp.value=q;f();inp.focus()},f}}
/* ---- teclado ---- */
addEventListener('keydown',e=>{const t=e.target,campo=t.matches?.('input,textarea');if(e.ctrlKey&&e.key.toLowerCase()=='b'){e.preventDefault();App.panelCtl?.[e.shiftKey?'oculta':'alterna']();return}
if(e.ctrlKey&&e.key.toLowerCase()=='l'){e.preventDefault();ponLetra(LETRAS[(LETRAS.indexOf(est.letra)+1)%3]);if(!est.musica)musica(true);return}
if(e.ctrlKey&&e.key=='ArrowRight'){e.preventDefault();sig();return}if(e.ctrlKey&&e.key=='ArrowLeft'){e.preventDefault();ant();return}if(e.ctrlKey&&e.key=='ArrowUp'){e.preventDefault();musica(true);return}if(e.ctrlKey&&e.key=='ArrowDown'){e.preventDefault();musica(false);return}
if(campo||e.ctrlKey||e.altKey||e.metaKey)return;
if(e.key==' '&&!t.closest?.('button,a,[role=slider]')||e.key==' '&&t.matches?.('[role=slider]')){e.preventDefault();toggle();return}
if(e.key=='Escape'){if($('#prueba')?.open)$('#prueba').open=false;else if(est.musica)musica(false);return}
if(e.key=='ArrowRight'&&!t.closest?.('[data-flechas]')){saltar(pos()+5);return}if(e.key=='ArrowLeft'&&!t.closest?.('[data-flechas]')){saltar(pos()-5);return}
if(e.key.length==1&&/[\p{L}\p{N}]/u.test(e.key)){const i=$('#buscar');if(i){if(est.musica)musica(false);i.focus()}}});
document.addEventListener('visibilitychange',()=>despierta());
/* ---- órdenes por atributo: data-hace="toggle" ---- */
const HACE={toggle:()=>toggle(),sig,ant,gusta:()=>gusta(),azar:()=>{est.azar=!est.azar;di('estado')},rep:()=>{est.rep={off:'all',all:'one',one:'off'}[est.rep];di('estado')},musica:()=>musica(!est.musica),cierra:()=>musica(false),mudo:()=>{est.mudo=!est.mudo;di('estado')},letra:(b)=>ponLetra(b.dataset.v),inicio:()=>{musica(false);const i=$('#buscar');if(i.value){i.value='';i.dispatchEvent(new Event('input'))}$('#inicio').scrollTo({top:0,behavior:est.mov=='sutil'?'auto':'smooth'})}};
document.addEventListener('click',e=>{const b=e.target.closest('[data-hace],[data-toca],[data-lista],[data-q]');if(!b)return;if(b.dataset.hace)HACE[b.dataset.hace]?.(b);else if(b.dataset.toca)tocar(b.dataset.toca,b.dataset.cola?.split(','));else if(b.dataset.lista){const l=LISTAS.find(x=>x.id==b.dataset.lista);tocar(l.cs[0],l.cs)}else if(b.dataset.q)App.buscaCtl?.pon(b.dataset.q)});
function refleja(){const s=cancion();if(!s)return;const g=est.gusta.has(s.id);$$('[data-hace=toggle]').forEach(b=>{b.innerHTML=ic(est.son?'pausa':'play');b.setAttribute('aria-label',est.son?'Pausa':'Reproducir')});$$('[data-hace=gusta]').forEach(b=>{b.setAttribute('aria-pressed',g);b.innerHTML=ic('cor')});$$('[data-hace=azar]').forEach(b=>b.setAttribute('aria-pressed',est.azar));$$('[data-hace=rep]').forEach(b=>{b.setAttribute('aria-pressed',est.rep!='off');b.dataset.modo=est.rep});$$('[data-hace=mudo]').forEach(b=>b.innerHTML=ic(est.mudo||!est.vol?'mudo':'vol'));$$('[data-hace=letra]').forEach(b=>b.setAttribute('aria-pressed',b.dataset.v==est.letra));$$('[data-toca]').forEach(b=>b.toggleAttribute('data-suena',b.dataset.toca==s.id))}
on('estado',refleja);on('cancion',refleja);on('letra',refleja);
/* ---- menú de prueba: es del prototipo, no de la app ---- */
function prueba(n){const d=document.createElement('details');d.id='prueba';d.innerHTML=`<summary title="Opciones del prototipo: no son de la app">${ic('prueba')}<span>Prototipo</span></summary><div class="caja">
<p>Estilo</p><div class="fila">${[['1-cartel','Cartel'],['2-cristal','Cristal'],['3-mesa','Mesa']].map(([k,t])=>`<a href="../${k}/index.html" ${k==n?'aria-current="page"':''}>${t}</a>`).join('')}</div>
<p>Canción</p><div class="fila col">${[['acuario','Japonés, portada oscura'],['cerezo','Coreano, portada clara'],['nube','Japonés, portada viva'],['persiana','Español, palabra a palabra'],['faro','Título larguísimo'],['tinta','Portada blanca, instrumental'],['marea','Letra sin tiempos'],['maqueta','Sin portada ni letra'],['eclipse','Portada negra']].map(([k,t])=>`<button data-toca="${k}">${t}</button>`).join('')}</div>
<p>Movimiento</p><div class="fila">${[['sutil','Sutil'],['equilibrado','Equilibrado'],['expresivo','Expresivo']].map(([k,t])=>`<button data-mov="${k}">${t}</button>`).join('')}</div>
<label><input type="checkbox" id="ahorro"> Bajo consumo</label>
<p class="nota">Suena en silencio: es una maqueta. Espacio pausa, Ctrl+↑ y Ctrl+↓ abren y cierran la música, Ctrl+L cambia la letra, Ctrl+B fija el panel, Ctrl+Mayús+B lo esconde. Escribir ya busca.</p></div>`;
($('#ventana')||document.body).prepend(d);const m=()=>$$('[data-mov]',d).forEach(b=>b.setAttribute('aria-pressed',b.dataset.mov==est.mov));on('mov',m);d.addEventListener('click',e=>{const b=e.target.closest('[data-mov]');if(b)ponMov(b.dataset.mov)});addEventListener('pointerdown',e=>{if(d.open&&!d.contains(e.target))d.open=false});const a=$('#ahorro',d);a.checked=!!lee('ahorro','');a.onchange=()=>consumo(a.checked);consumo(a.checked);m()}
function arranca(nombre){prueba(nombre);ponMov(par.get('mov')||(quieto.matches?'sutil':lee('mov','equilibrado')));quieto.addEventListener('change',()=>ponMov(quieto.matches?'sutil':'equilibrado'));raiz.dataset.son=est.son?1:0;raiz.dataset.letra=est.letra;raiz.dataset.musica=0;raiz.dataset.busca=0;const c=par.get('c');if(c){let i=est.cola.indexOf(c);if(i<0){est.cola.unshift(c);i=0}est.i=i}di('cancion');di('estado');mus?.medir(true);if(par.get('musica'))musica(true,{ya:true});despierta();document.fonts.ready.then(()=>{di('fuentes');mus?.medir(true)});requestAnimationFrame(()=>requestAnimationFrame(()=>raiz.dataset.arrancado=1))}
window.App={I,HACE,lee,guarda,consumo,poner,est,on,di,$,$$,muelle,cuadro,despierta,cancion,pos,saltar,toggle,tocar,sig,ant,gusta,tema,ic,cara,esc,viajera,musica,usaMusica,ponLetra,LETRAS,lineaHTML,sigueLetra,indice,desliza,panel,buscador,arranca,mmss,mov,raiz,refleja,proximas:n=>Array.from({length:n},(_,k)=>S[est.cola[(est.i+1+k)%est.cola.length]])};
})();
