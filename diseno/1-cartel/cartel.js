(()=>{
const {$,$$,on,est,cancion,pos,muelle,ic,esc,cara,tema,raiz}=App,{S,LISTAS,SUGERENCIAS,BUSCADO,color,mmss,img}=DATOS;
const idi=t=>/[ぁ-んァ-ヶ]/.test(t)||/^[一-龠]+$/.test(t)?' lang="ja"':/[가-힣]/.test(t)?' lang="ko"':'';
/* ---- cajista: mide a tres anchos y resuelve el ancho exacto de letra que llena el renglón ---- */
const AN=[25,100,151];
function mide(rs){const r=rs.map(()=>[]);rs.forEach(e=>e.style.fontSize='100px');for(const w of AN){rs.forEach(e=>e.style.setProperty('--w',w));rs.forEach((e,i)=>r[i].push(e.getBoundingClientRect().width||1))}return r}
function ancho(f,quiero){if(quiero<=f[0])return 25;if(quiero>=f[2])return 151;return quiero<f[1]?25+75*(quiero-f[0])/(f[1]-f[0]||1):100+51*(quiero-f[1])/(f[2]-f[1]||1)}
function ajusta(e,f,W,tam,max=1e3){let w=ancho(f,W*100/tam),nat=w<=25?f[0]:w>=151?f[2]:W*100/tam;tam=Math.min(max,W*100/nat);e.style.setProperty('--w',w.toFixed(2));e.style.fontSize=tam.toFixed(2)+'px';return tam}
/* reparte palabras en renglones para llenar W × H */
function compon(caja,trozos,W,H,{max=230,k0=1,kmax=6,extra=0,sep=' ',lh=1}={}){
 caja.innerHTML=trozos.map(t=>`<span class="ren">${t}</span>`).join('');const f=mide($$('.ren',caja));const esp=sep?22:4;
 let mejor=null;for(let k=k0;k<=Math.min(kmax,trozos.length);k++){const tot=f.reduce((a,b)=>a+b[1]+esp,0),filas=[[]];let q=0,ac=0;f.forEach((x,i)=>{const an=x[1]+esp;if(filas.length<k&&filas.at(-1).length&&(ac+an/2>tot/k*filas.length||trozos.length-i<=k-filas.length))filas.push([]);filas.at(-1).push(i);ac+=an});
  const m=filas.map(F=>AN.map((_,j)=>F.reduce((a,i)=>a+f[i][j]+esp,-esp)));let tam=m.map(x=>Math.min(max,W*100/x[1]));let alto=tam.reduce((a,b)=>a+b*(lh+extra),0);
  if(alto>H){const g=H/alto;tam=tam.map(t=>t*g)}else{const g=Math.min(1.7,H/alto);tam=tam.map((t,i)=>Math.min(max,t*g,W*100/m[i][0]))}
  const tope=Math.min(...tam)*1.75;tam=tam.map(t=>Math.min(t,tope));alto=tam.reduce((a,b)=>a+b*(lh+extra),0);const lleno=tam.reduce((a,t,i)=>a+Math.min(1,m[i][2]*t/100/W),0)/k;const n=Math.min(alto,H)/H*lleno**2;if(!mejor||n>mejor.n+.02)mejor={n,filas,m,tam}}
 caja.innerHTML=mejor.filas.map(F=>`<span class="ren">${F.map(i=>trozos[i]).join(sep)}</span>`).join('');const rs=$$('.ren',caja);const mm=mide(rs);rs.forEach((e,i)=>ajusta(e,mm[i],W,mejor.tam[i],max));return mejor}

/* ---- inicio: una frase que se lee ---- */
const bl=id=>{const l=LISTAS.find(x=>x.id==id);return`<button data-lista="${id}"${idi(l.n)}>${esc(l.n)}</button><sup>${l.num}</sup>`},bs=id=>`<button data-toca="${id}"${idi(S[id].t)}>${esc(S[id].t)}</button>`,bq=q=>`<button data-q="${esc(q)}"${idi(q)}>${esc(q)}</button>`;
const FILAS=[['Anoche te quedaste en',.62],[bl('coche'),1.15],[`Hoy han sonado ${bl('openings')} y ayer ${bl('estudio')}`,.46],[`${bl('jueves')} te espera`,.72],[`También ${bl('lluvia')} ${bl('gym')} ${bl('raras')} ${bl('padre')}`,.42],
[`Sin estrenar: ${bs('marmol')}, ${bs('prisma')}`,.6],[`${bs('azulejo')}, ${bs('estanque')} y ${bs('eclipse')}`,.62],[`Buscaste ${BUSCADO.map(bq).join(', ')}`,.2,'fina'],[bl('verano'),.3]];
$('#cartel').innerHTML=FILAS.map(([h,,c],i)=>`<div class="ren ${c||''}" style="--va:${i%2?1:-1}">${h}</div>`).join('');
function cajaInicio(){const c=$('#inicio'),W=c.clientWidth-parseFloat(getComputedStyle(c).paddingLeft)*2;const rs=$$('#cartel .ren');const f=mide(rs);const base=Math.min(190,Math.max(64,W*.113));rs.forEach((e,i)=>ajusta(e,f[i],W,Math.max(17,FILAS[i][1]*base)))}

/* asoma la portada y todo se tiñe */
const as=$('#asoma'),ax=muelle(0,()=>pa(),{resp:.3}),ay=muelle(0,()=>pa(),{resp:.3});ax.eps=ay.eps=.1;const pa=()=>as.style.transform=`translate3d(${ax.v}px,${ay.v}px,0)`;let mira=null;
// siempre debajo o encima del nombre señalado, nunca tapándolo
const donde=(e,b=mira)=>{const m=236,q=b.getBoundingClientRect();let x=Math.min(innerWidth-m-64,e.clientX+20),y=q.bottom+6;if(y+m>innerHeight-112)y=q.top-m-6;return[x,Math.max(8,y)]};
function sen(b,e){if(b===mira)return;if(mira)delete mira.dataset.on;mira=b;if(!b){delete raiz.dataset.mira;delete as.dataset.ve;tema(color(cancion()));return}
 const l=b.dataset.lista&&LISTAS.find(x=>x.id==b.dataset.lista),s=b.dataset.toca&&S[b.dataset.toca];if(!l&&!s)return sen(null);b.dataset.on='';raiz.dataset.mira='';const cs=l?l.cs.slice(0,3).map(i=>S[i]).reverse():[s];as.innerHTML=cs.map(c=>`<div>${cara(c)}</div>`).join('');const [x,y]=donde(e);const ya=!('ve'in as.dataset);ax.a(x,{ya});ay.a(y,{ya});as.offsetWidth;as.dataset.ve='';tema(color(cs.at(-1)))}
$('#cartel').addEventListener('pointermove',e=>{if(e.pointerType=='touch')return;const b=e.target.closest('button');sen(b,e);if(b){const [x,y]=donde(e);ax.a(x);ay.a(y)}});$('#cartel').addEventListener('pointerleave',()=>sen(null));
$('#cartel').addEventListener('focusin',e=>{if(e.target.matches(':focus-visible')){const q=e.target.getBoundingClientRect();sen(e.target,{clientX:q.left+q.width*.6,clientY:q.bottom-20})}});$('#cartel').addEventListener('focusout',()=>sen(null));$('#cartel').addEventListener('click',()=>sen(null));

/* ---- buscar ---- */
App.buscaCtl=App.buscador($('#buscar'),(r,q)=>{const h=$('#hallado');if(!r)return h.innerHTML='';const n=r.c.length+r.l.length;if(!n)return h.innerHTML=`<p>Nada con «${esc(q)}» en esta maqueta. Prueba con «cobre», «hikari» o «lluvia».</p>`;
 h.innerHTML=r.l.slice(0,3).map(l=>`<button data-lista="${l.id}"><span class="ren"${idi(l.n)}>${esc(l.n)}<small lang="es">${l.num} canciones</small></span></button>`).join('')+r.c.slice(0,8).map(s=>`<button data-toca="${s.id}"><span class="ren"${idi(s.t)}>${esc(s.t)}<small>${esc(s.a)}</small></span></button>`).join('');
 const W=h.clientWidth,rs=$$('.ren',h),f=mide(rs);const t=Math.max(34,Math.min(130,(innerHeight-190)/Math.max(1,rs.length)*.88));rs.forEach((e,i)=>{const w=ancho(f[i],W*100/t);ajusta(e,f[i],W,t,t)})});

/* ---- panel ---- */
$('#panel').innerHTML=`<div class="lista">${LISTAS.map(l=>`<button data-lista="${l.id}"${idi(l.n)}><span>${esc(l.n)}</span><small lang="es">${l.num} canciones, ${l.hace}</small></button>`).join('')}</div><div class="pie"><button data-fija>${ic('fija')}Fijar</button><button data-oculta>${ic('oculta')}Esconder</button></div>`;
App.panelCtl=App.panel($('#panel'));

/* ---- barra: el título se rellena ---- */
$('[data-hace=ant]').innerHTML=ic('ant');$('[data-hace=sig]').innerHTML=ic('sig');$('.modos').innerHTML=[['nada','l0','Sin letra'],['una','l1','Una línea'],['toda','l2','Toda la letra']].map(([v,i,t])=>`<button data-hace="letra" data-v="${v}" aria-label="${t}" title="${t}">${ic(i)}</button>`).join('');
const ren=$('.renglon'),rt=$('.renglon .t');let Wr=1;
function titulo(){const s=cancion();const l=idi(s.t);rt.className='t ren';rt.innerHTML=`<span${l}>${esc(s.t)}</span>${s.lect?` <span style="font-weight:380">${esc(s.lect)}</span>`:''}`;Wr=ren.clientWidth;ajusta(rt,mide([rt])[0],Wr,42,44);$('.quien').innerHTML=`${esc(s.a)}${s.al&&s.al!=s.t?', '+esc(s.al):''}`}
App.desliza(ren,{lee:()=>pos()/cancion().dur,pon:v=>App.saltar(v*cancion().dur),texto:()=>mmss(pos())+' de '+mmss(cancion().dur)});
const dv=App.desliza($('.vol'),{lee:()=>est.mudo?0:est.vol,pon:v=>{est.vol=v;est.mudo=false;pv()},paso:.05});const pv=()=>$('.vol').style.setProperty('--v',est.mudo?0:est.vol);on('estado',()=>{pv();dv()});
let seg=-1,av=-1;App.cuadro.push(p=>{const a=Math.round(p/cancion().dur*Wr*2)/2;if(a!==av){av=a;ren.style.setProperty('--av',a)}const k=Math.floor(p);if(k!==seg){seg=k;$('.tiempo').textContent=`${mmss(p)} / ${mmss(cancion().dur)}`}});

/* ---- música ---- */
const vj=App.viajera($('#viajera'),{barra:$('#huecoBarra'),grande:$('#musica .hueco'),alPaso:v=>{raiz.style.setProperty('--p',v.toFixed(4));$('#musica').classList.toggle('ve',v>.02)}});App.usaMusica(vj,$('#barra'));
const tit=$('.titular'),dic=$('.dicho'),muro=$('.muro'),rollo=$('.rollo');const scr=muelle(0,v=>{rollo.style.transform=`translate3d(0,${-v}px,0)`},{resp:.62});scr.eps=.2;let ys=[],vivo=-1,libre=0;
const trozos=(l,L)=>App.lineaHTML(l,L).match(/<span class="pal"[\s\S]*?(?=<span class="pal"|$)/g).map(x=>x.replace(/<span class="lat" lang="ko-Latn">.*$/,'').trim());
function pintaTit(){const s=cancion(),l=idi(s.t),h=$('h1',tit);h.lang=l.match(/ja|ko/)?.[0]||'';if(!h.lang)h.removeAttribute('lang');$('.de',tit).innerHTML=`<b>${esc(s.a)}</b>${s.al&&s.al!=s.t?', '+esc(s.al):''}${s.lect?`<br>${esc(s.lect)}`:''}`;const W=tit.clientWidth,H=tit.clientHeight;if(est.letra=='toda'||W<20)return;
 const t=s.t.split(' ').map(esc);if(est.letra=='nada')compon(h,t,W,H-90,{max:Math.min(260,W*.42),kmax:9,extra:-.06});else compon(h,t,W,Math.min(110,innerHeight*.13),{max:64,kmax:3})}
function pintaMuro(){const s=cancion(),L=s.L;vivo=-1;if(est.letra!='toda')return;const W=muro.clientWidth;
 if(!L){rollo.innerHTML=`<p class="aviso">${s.instr?'Es instrumental: aquí manda la música.':s.p?'No hay letra para esta canción todavía.':'Un archivo tuyo, sin letra.'}</p>`;ys=[];scr.a(0,{ya:true});return}
 rollo.innerHTML=L.l.map((l,i)=>`<button class="verso" data-n="${i}" data-sync="${L.sync}" ${L.idioma!='es'&&L.idioma!='en'?`lang="${L.idioma}"`:''}></button>`).join('');const vs=$$('.verso',rollo);
 // toda la tanda se mide junta: tres maquetaciones, no tres por línea
 vs.forEach((v,i)=>{const l=L.l[i];const lat=L.idioma=='ko'?`<span class="lat" lang="ko-Latn">${esc(l.lat)}</span>`:'';v.innerHTML=`<span class="ren">${trozos(l,L).join(L.idioma=='ja'?'':' ')}${lat}</span>`});const rs=$$('.ren',rollo),f=mide(rs);const max=Math.min(210,innerHeight*.24),nat=Math.min(max,Math.max(58,W*.105));rs.forEach((e,i)=>ajusta(e,f[i],W,Math.max(nat*.8,Math.min(max,W*100/f[i][1])),max));
 const H=muro.clientHeight;ys=vs.map(v=>v.offsetTop+v.offsetHeight/2-H*.46);if(L.sync=='none'){muro.classList.add('libre');scr.a(-90,{ya:true})}else muro.classList.remove('libre')}
let ult=null;function pintaDicho(i,L,s){if(est.letra!='una')return;const W=dic.clientWidth,H=dic.clientHeight;if(W<20)return;const n=document.createElement('div');n.className='verso act';
 if(!L||L.sync=='none'){n.innerHTML=`<p class="aviso">${!L?(s.instr?'Instrumental':s.p?'Sin letra todavía':'Un archivo tuyo, sin letra'):'Esta letra no tiene tiempos: ábrela entera para leerla.'}</p>`;dic.replaceChildren(n);ult=null;tit.classList.add('sin');
  const h=document.createElement('div');n.prepend(h);if(/ja|ko/.test(idi(s.t)))h.lang=idi(s.t).match(/ja|ko/)[0];h.className='gran';compon(h,s.t.split(' ').map(esc),W,H-60,{max:Math.min(260,H*.7),kmax:4});return}
 tit.classList.remove('sin');if(i<0){n.innerHTML='<span class="ren espera" style="font-size:'+Math.min(150,H*.5)+'px"><i style="--n:.3"></i><i style="--n:.62"></i><i style="--n:.44"></i></span>';dic.replaceChildren(n);ult=n;return}
 n.dataset.sync=L.sync;if(/ja|ko/.test(L.idioma))n.lang=L.idioma;n.style.visibility='hidden';dic.append(n);const l=L.l[i];const extra=L.idioma=='ja'?.62:.1;compon(n,trozos(l,L),W,H-(L.idioma=='ko'?40:0),{max:Math.min(300,H*.8),kmax:4,extra,sep:L.idioma=='ja'?'':' '});if(L.idioma=='ko')n.insertAdjacentHTML('beforeend',`<span class="lat" lang="ko-Latn" style="font-size:22px;color:var(--suave)">${esc(l.lat)}</span>`);n.style.visibility='';
 const v=ult;ult=n;$$('.verso',dic).forEach(x=>{if(x!==n&&x!==v)x.remove()});const q=est.mov=='sutil';if(v)v.animate([{opacity:getComputedStyle(v).opacity,transform:'none'},{opacity:0,transform:q?'none':'translateY(-7%)'}],{duration:q?90:200,easing:'cubic-bezier(.4,0,1,1)',fill:'forwards'}).onfinish=()=>v.remove();n.animate([{opacity:0,transform:q?'none':'translateY(9%)'},{opacity:1,transform:'none'}],{duration:q?120:420,easing:'cubic-bezier(.16,1,.3,1)',delay:v&&!q?60:0,fill:'backwards'})}
const seg2=App.sigueLetra({linea(i,L,s){if(est.letra=='una')pintaDicho(i,L,s);if(est.letra=='toda'&&ys.length&&L.sync!='none'){$$('.verso',rollo).forEach((v,k)=>{v.classList.toggle('act',k==i);v.classList.toggle('pas',k<i);if(k!=i)$$('.tx',v).forEach(t=>t.style.removeProperty('--f'))});if(performance.now()>libre)scr.a(ys[Math.max(0,i)],{ya:vivo<0});vivo=i}},
 relleno(fs,i){const c=est.letra=='una'?ult:est.letra=='toda'?rollo.children[i]:null;if(!c||!est.musica)return;const t=c.querySelectorAll('.pal');fs.forEach((f,k)=>{const e=t[k];if(e&&e._f!==f){e._f=f;e.firstElementChild.style.setProperty('--f',f);e.classList.toggle('canta',f>0&&f<1)}})}});
muro.addEventListener('wheel',e=>{if(!ys.length)return;libre=performance.now()+3500;scr.a(Math.max(-200,Math.min(ys.at(-1)+200,scr.meta+e.deltaY)))},{passive:true});
muro.addEventListener('click',e=>{const v=e.target.closest('.verso');const L=cancion().L;if(v&&L.sync!='none'){libre=0;App.saltar(L.l[v.dataset.n].t0)}});
function todo(){if(!fuentes)return;pintaTit();pintaMuro();ult=null;dic.replaceChildren();seg2.otra()}
let fuentes=false;
on('cancion',()=>{const s=cancion();if(!mira)tema(color(s));const v=$('#viajera'),n=document.createElement('div');n.innerHTML=cara(s);n.firstChild.style.cssText='position:absolute;inset:0';v.append(n);n.animate([{opacity:0},{opacity:1}],{duration:260,easing:'ease-out'}).onfinish=()=>{while(v.firstChild!==n)v.firstChild.remove()};titulo();seg=-1;todo()});
on('musica',()=>fuentes&&titulo());on('letra',todo);on('fuentes',()=>{fuentes=true;cajaInicio();titulo();todo()});
on('panel',()=>{if(fuentes){const izq={fijo:300,oculto:0}[raiz.dataset.panel]??-1;if(izq!==cajaInicio.z){cajaInicio.z=izq;setTimeout(cajaInicio,340)}}});
let tr;addEventListener('resize',()=>{cancelAnimationFrame(tr);tr=requestAnimationFrame(()=>{cajaInicio();titulo();todo()})});
App.arranca('1-cartel');
})();
