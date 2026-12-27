(()=>{
const {$,$$,on,est,cancion,pos,muelle,ic,esc,cara,tema,raiz}=App,{S,LISTAS,SUGERENCIAS,BUSCADO,color,mmss,img,horas}=DATOS;
const idi=t=>/[ぁ-んァ-ヶ]/.test(t)||/^[一-龠]+$/.test(t)?' lang="ja"':/[가-힣]/.test(t)?' lang="ko"':'';
/* ---- cristal acanalado: cada estría es una lente que repite un trozo de la imagen. Se pinta una vez ---- */
const fotos=new Map();const foto=(src)=>fotos.get(src)||fotos.set(src,new Promise(r=>{const i=new Image();i.onload=()=>r(i);i.onerror=()=>r(null);i.src=src})).get(src);
const blan=document.createElement('canvas');
async function acanala(cv,s,{ancho,alto,estria,lente=2.6,borroso=3}){cv.width=ancho;cv.height=alto;const x=cv.getContext('2d');const t=document.createElement('canvas');t.width=ancho;t.height=alto;const y=t.getContext('2d');
 if(s.p){const i=await foto(img(s));if(!i)return;const e=Math.max(ancho/i.width,alto/i.height);y.filter=`blur(${borroso}px)`;const w=i.width*e*1.06,h=i.height*e*1.06;y.drawImage(i,(ancho-w)/2,(alto-h)/2,w,h)}else{const g=y.createLinearGradient(0,0,ancho,alto);g.addColorStop(0,`oklch(.6 ${s.cc} ${s.h})`);g.addColorStop(.55,`oklch(.34 ${s.cc} ${s.h+20})`);g.addColorStop(1,`oklch(.5 ${s.cc} ${s.h+50})`);y.fillStyle=g;y.fillRect(0,0,ancho,alto)}
 const n=6;for(let a=0;a<ancho;a+=estria){for(let k=0;k<n;k++){const u=(k+.5)/n*2-1,des=Math.sin(u*1.35)*estria*lente*-.5;const sx=Math.max(0,Math.min(ancho-estria/n-1,a+(k+.5)*estria/n+des-estria/n/2));x.drawImage(t,sx,0,estria/n,alto,a+k*estria/n,0,estria/n+.6,alto)}
  const g=x.createLinearGradient(a,0,a+estria,0);g.addColorStop(0,'#0000004d');g.addColorStop(.1,'#ffffff38');g.addColorStop(.32,'#ffffff08');g.addColorStop(.75,'#00000014');g.addColorStop(1,'#00000052');x.fillStyle=g;x.fillRect(a,0,estria+.5,alto)}}
let turno=0;async function fondo(){const m=++turno,s=cancion(),c=document.createElement('canvas');const e=.6;await acanala(c,s,{ancho:Math.ceil(innerWidth*e),alto:Math.ceil(innerHeight*e),estria:Math.max(20,innerWidth*e/44),borroso:5});
 // las portadas claras se atenúan aquí, en el lienzo: el texto blanco se lee igual sobre todas
 const os=Math.max(0,Math.min(.42,(color(s).luz-.28)*.72));const x=c.getContext('2d');x.globalCompositeOperation='multiply';x.fillStyle=`oklch(${1-os} ${Math.min(.1,color(s).c*.9)} ${color(s).h})`;x.fillRect(0,0,c.width,c.height);if(m!==turno)return;const f=$('#fondo');f.append(c);c.animate([{opacity:0},{opacity:1}],{duration:est.mov=='sutil'?120:620,easing:'ease'}).onfinish=()=>{while(f.firstChild&&f.firstChild!==c)f.firstChild.remove()}}

/* ---- inicio ---- */
const L4=['coche','openings','jueves','estudio'].map(i=>LISTAS.find(l=>l.id==i)),resto=LISTAS.filter(l=>!L4.includes(l));
$('#casa').innerHTML=`<div class="antes">${BUSCADO.map(q=>`<button data-q="${esc(q)}"${idi(q)}>${esc(q)}</button>`).join('')}</div>
<div class="vidriera">${L4.map(l=>`<button class="hoja" data-lista="${l.id}"><canvas></canvas><span class="clara">${cara(S[l.cs[0]])}</span><span class="da">${ic('play')}</span><span class="pie"><b${idi(l.n)}>${esc(l.n)}</b><small>${l.num} canciones, ${l.hace}</small></span></button>`).join('')}</div>
<div class="mas-listas">${resto.map(l=>`<button data-lista="${l.id}" title="${esc(l.n)}"><i>${cara(S[l.cs[0]],1)}</i><b${idi(l.n)}>${esc(l.n)}</b></button>`).join('')}</div>
<h2>Para descubrir hoy</h2><div class="nuevas">${SUGERENCIAS.map(([i,p])=>`<button data-toca="${i}"><i>${cara(S[i])}</i><b${idi(S[i].t)}>${esc(S[i].t)}</b><small>${esc(p)}</small></button>`).join('')}</div>`;
const hojas=()=>$$('.hoja').forEach((h,i)=>{const w=h.clientWidth,a=h.clientHeight;if(w&&a)acanala($('canvas',h),S[L4[i].cs[0]],{ancho:w,alto:a,estria:Math.max(18,w/(i?11:17)),borroso:4})});
const fila=s=>`<button class="fila" data-toca="${s.id}"><i>${cara(s,1)}</i><div style="min-width:0"><b${idi(s.t)}>${esc(s.t)}</b><small>${esc(s.a)}</small></div><span>${mmss(s.dur)}</span></button>`;
App.buscaCtl=App.buscador($('#buscar'),(r,q)=>{const h=$('#hallado');if(!r)return h.innerHTML='';h.innerHTML=r.c.length+r.l.length?r.c.slice(0,1).map(fila).join('')+r.l.map(l=>`<button class="fila" data-lista="${l.id}"><i>${cara(S[l.cs[0]],1)}</i><div style="min-width:0"><b>${esc(l.n)}</b><small>Lista, ${l.num} canciones</small></div><span></span></button>`).join('')+r.c.slice(1,9).map(fila).join(''):`<p>Nada con «${esc(q)}» en esta maqueta. Prueba con «cobre», «hikari» o «lluvia».</p>`;App.refleja()});

/* ---- panel ---- */
$('#panel').innerHTML=`<div class="lista">${LISTAS.map(l=>`<button data-lista="${l.id}" aria-label="${esc(l.n)}"><i>${cara(S[l.cs[0]],1)}</i><span><b${idi(l.n)}>${esc(l.n)}</b><small>${l.num} canciones, ${horas(l.min)}</small></span></button>`).join('')}</div><div class="pie"><button data-fija>${ic('fija')}Fijar</button><button data-oculta>${ic('oculta')}Esconder</button></div>`;
App.panelCtl=App.panel($('#panel'));on('panel',()=>setTimeout(hojas,360));

/* ---- barra ---- */
for(const k of ['ant','sig','azar','rep'])$(`[data-hace=${k}]`).innerHTML=ic(k);
$('.modos').innerHTML=[['nada','l0','Sin letra'],['una','l1','Una línea'],['toda','l2','Toda la letra']].map(([v,i,t])=>`<button data-hace="letra" data-v="${v}" aria-label="${t}" title="${t}">${ic(i)}</button>`).join('');
const canto=$('.canto'),cur=$('.cursor');App.desliza(canto,{lee:()=>pos()/cancion().dur,pon:v=>App.saltar(v*cancion().dur),texto:()=>mmss(pos())+' de '+mmss(cancion().dur),previa:v=>{cur.style.left=Math.max(3,Math.min(97,v*100))+'%';cur.textContent=mmss(v*cancion().dur)}});
const pv=()=>$('.vol').style.setProperty('--v',est.mudo?0:est.vol);const dv=App.desliza($('.vol'),{lee:()=>est.mudo?0:est.vol,pon:v=>{est.vol=v;est.mudo=false;pv()},paso:.05});on('estado',()=>{pv();dv()});
let seg=-1,av=-1;App.cuadro.push(p=>{const a=(p/cancion().dur).toFixed(4);if(a!==av){av=a;canto.style.setProperty('--av',a)}const k=Math.floor(p);if(k!==seg){seg=k;$('.tiempo').textContent=`${mmss(p)} / ${mmss(cancion().dur)}`}});

/* ---- música ---- */
const mz=$('#musica');const vj=App.viajera($('#viajera'),{barra:$('#huecoBarra'),grande:$('#musica .hueco'),alPaso:v=>{raiz.style.setProperty('--p',v.toFixed(4));mz.classList.toggle('ve',v>.02)}});App.usaMusica(vj,$('#barra'));
const rollo=$('.rollo'),letra=$('.letra'),dic=$('.dicho');const scr=muelle(0,v=>rollo.style.transform=`translate3d(0,${-v}px,0)`,{resp:.7});scr.eps=.2;let ys=[],vivo=-1,libre=0,ult=null;
const vz=(l,L,i)=>`<button class="verso" data-n="${i}" data-sync="${L.sync}" lang="${L.idioma}">${App.lineaHTML(l,L)}</button>`;
function rotulo(){const s=cancion(),h=$('.titular h1');h.textContent=s.t;h.classList.toggle('largo',s.t.length>54);$('.titular .de').innerHTML=esc(s.a)+(s.lect?`, <span>${esc(s.lect)}</span>`:'');$('.quien b').textContent=s.t;$('.quien span').textContent=s.a+(s.al?', '+s.al:'')}
const aviso=s=>s.L?.sync=='none'?'Esta letra no tiene tiempos. Ábrela entera para leerla.':s.instr?'Instrumental':s.p?'Sin letra todavía':'Un archivo tuyo, sin letra';
function pinta(){const s=cancion(),L=s.L;raiz.classList.toggle('con-letra',est.letra=='toda');vivo=-1;ult=null;dic.innerHTML='';if(est.letra=='toda'){letra.classList.toggle('libre',L?.sync=='none');rollo.innerHTML=L?L.l.map((l,i)=>vz(l,L,i)).join(''):`<p class="aviso">${aviso(s)}</p>`;mideY()}else rollo.innerHTML='';sl.otra()}
function mideY(){const H=letra.clientHeight;ys=$$('.verso',rollo).map(v=>v.offsetTop+v.offsetHeight/2-H*.44);if(!cancion().L||cancion().L.sync=='none'){scr.a(cancion().L?-H*.2:0,{ya:true});if(!cancion().L)ys=[]}}
const sl=App.sigueLetra({linea(i,L,s){
 if(est.letra=='una'){const n=document.createElement('div');n.className='verso act';if(!L||L.sync=='none')n.innerHTML=`<h3>${esc(s.t.length>60?s.t.slice(0,58)+'…':s.t)}</h3><p class="aviso" style="margin:6px auto 0">${aviso(s)}</p>`;else if(i<0)n.innerHTML=`<div><h3>${esc(s.t.length>60?s.t.slice(0,58)+'…':s.t)}</h3><p class="aviso" style="margin:4px auto 0">${esc(s.a)}</p></div>`;else{n.dataset.sync=L.sync;n.lang=L.idioma;n.innerHTML=App.lineaHTML(L.l[i],L)}
  const v=ult,q=est.mov=='sutil';ult=n;$$('.verso',dic).forEach(x=>x!==v&&x.remove());dic.append(n);if(v)v.animate([{opacity:getComputedStyle(v).opacity,filter:'blur(0)',transform:'none'},{opacity:0,filter:q?'none':'blur(8px)',transform:q?'none':'translateY(-22px)'}],{duration:q?90:260,easing:'ease-in',fill:'forwards'}).onfinish=()=>v.remove();n.animate([{opacity:0,filter:q?'none':'blur(8px)',transform:q?'none':'translateY(22px)'},{opacity:1,filter:'blur(0)',transform:'none'}],{duration:q?120:480,easing:'cubic-bezier(.16,1,.3,1)',delay:v&&!q?70:0,fill:'backwards'})}
 if(est.letra=='toda'&&L&&L.sync!='none'){$$('.verso',rollo).forEach((v,k)=>{v.classList.toggle('act',k==i);if(k!=i)$$('.tx',v).forEach(t=>t.style.removeProperty('--f'))});if(performance.now()>libre)scr.a(ys[Math.max(0,i)]||0,{ya:vivo<0});vivo=i}},
 relleno(fs,i){if(!est.musica)return;const c=est.letra=='una'?ult:est.letra=='toda'?rollo.children[i]:null;if(!c)return;const t=c.querySelectorAll('.pal');fs.forEach((f,k)=>{const e=t[k];if(e&&e._f!==f){e._f=f;e.firstElementChild.style.setProperty('--f',f);e.classList.toggle('canta',f>0&&f<1)}})}});
letra.addEventListener('wheel',e=>{if(!ys.length)return;libre=performance.now()+3500;scr.a(Math.max(-300,Math.min(ys.at(-1)+200,scr.meta+e.deltaY)))},{passive:true});
letra.addEventListener('click',e=>{const v=e.target.closest('.verso'),L=cancion().L;if(v&&L.sync!='none'){libre=0;App.saltar(L.l[v.dataset.n].t0)}});
on('cancion',()=>{const s=cancion();tema(color(s));const v=$('#viajera'),n=document.createElement('div');n.innerHTML=cara(s);n.firstChild.style.cssText='position:absolute;inset:0';v.append(n);n.animate([{opacity:0},{opacity:1}],{duration:300,easing:'ease-out'}).onfinish=()=>{while(v.firstChild!==n)v.firstChild.remove()};rotulo();seg=-1;fondo();pinta()});
on('letra',pinta);on('fuentes',()=>{hojas();pinta()});let tr;addEventListener('resize',()=>{clearTimeout(tr);tr=setTimeout(()=>{fondo();hojas();if(est.letra=='toda'){mideY();sl.otra()}},120)});
App.arranca('2-cristal');
})();
