// COLA: cajón que sale de la barra. Se arrastra, se quita con Supr y se deshace.
(()=>{
const {$,on,est,cancion,ic,esc,raiz}=App,{S}=DATOS,{P}=C;
const K=$('#cola');K.innerHTML=`<header><h2>Cola</h2>${P.b('Vaciar','data-hacer="vacia"','','sutil')}${P.bi('x','Cerrar la cola','data-hacer="cola"')}</header><div class="ahora tabla"></div><div class="lin"><span class="corta"></span></div><div class="cu"><div class="tabla"></div></div>`;
const caja=$('.cu .tabla',K),rueda=$('.cu',K);let n=0,ig=false;const abierta=()=>raiz.dataset.cola=='1';
const items=()=>est.cola.slice(est.i+1).map(id=>({k:n++,s:S[id]}));
const escribe=()=>{est.cola=[...est.cola.slice(0,est.i+1),...v.items.map(x=>x.s.id)];ig=true;App.di('cola');ig=false;cab()};
const v=C.lista(caja,{items:[],rueda,clave:x=>x.k,pinta:x=>P.fila(x.s,{asa:1,actual:false}),mueve:escribe});
const quita=i=>{const x=v.items[i];if(!x)return;v.quita(i);escribe();C.aviso(`«${esc(C.corto(x.s.t))}» fuera de la cola`,{i:'x',acc:'Deshacer',hace:()=>{v.items.splice(i,0,x);escribe();v.pon(v.items)}})};
C.zona(caja,{dame:()=>est.cola.slice(est.i+1).map(i=>S[i]),quita,quitaT:'Quitar de la cola',pon:i=>{est.i+=i+1;est.son=true;raiz.dataset.son=1;App.poner();App.di('estado')}});
const nada=()=>raiz.dataset.estado=='nada';
function cab(){const m=v.items.length,de=C.cola.de;$('.ahora',K).innerHTML=nada()?'':P.fila(cancion(),{actual:true});const l=$('.lin',K);l.hidden=!m;$('span',l).textContent=(de?`Después, de «${C.corto(de.n)}»`:'Después')+(m?`: ${m} ${m==1?'canción':'canciones'}`:'');$('[data-hacer=vacia]',K).hidden=!m;let vz=$('.nadie',K);if(!m){if(!vz){vz=document.createElement('div');vz.className='nadie';rueda.append(vz)}vz.innerHTML=`<p style="color:var(--suave);padding:18px 6px 14px;max-width:34ch;line-height:1.45">${nada()?'Aquí se ve lo que viene después. Pon una lista y se llena sola.':'No hay nada después de esta. Al terminar, el silencio.'}</p>${nada()||Api.vacia?'':P.b('Seguir con sugerencias','data-hacer="sigue"','play')}`}else vz?.remove()}
const pinta=()=>{if(!abierta())return;v.pon(nada()?[]:items());cab()};
C.HACER.sigue=()=>C.despues(Api.home().suggestions[0][1].map(i=>S[i]));
C.HACER.vacia=()=>{const a=est.cola.slice(est.i+1);est.cola.length=est.i+1;App.di('cola');C.aviso('Cola vacía',{i:'cola',acc:'Deshacer',hace:()=>{est.cola.push(...a);App.di('cola')}})};
C.verCola=x=>{raiz.dataset.cola=x?1:0;$('#bCola').setAttribute('aria-pressed',!!x);if(x)pinta();else if(K.contains(document.activeElement))$('#bCola').focus({preventScroll:true})};C.HACER.cola=()=>C.verCola(!abierta());raiz.dataset.cola=0;
on('cola',()=>ig||pinta());on('cancion',pinta);on('listas',cab);
/* la cola se cierra al pulsar fuera, pero no al usar la barra ni un menú */
addEventListener('pointerdown',e=>{if(abierta()&&!e.target.closest('#cola,#barra,#menu,#avisos,#prueba'))C.verCola(false)});
addEventListener('keydown',e=>{if(e.key=='Escape'&&abierta()&&$('#menu').hidden){e.stopImmediatePropagation();C.verCola(false)}if(e.ctrlKey&&e.key.toLowerCase()=='j'){e.preventDefault();C.HACER.cola()}},true);
})();
