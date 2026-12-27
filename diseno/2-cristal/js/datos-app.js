// Datos de muestra con la forma de docs/API.md (home, playlist, songs, downloads, review…), con nombres cortos.
// Solo este archivo sabe que son inventados: las pantallas piden a Api y no a DATOS.
(()=>{
const {S,CANCIONES,LISTAS}=DATOS;
`coral|珊瑚のスピード|ミナミ電波|青い回遊|coral|219|Sango no supīdo
coral2|満潮|ミナミ電波|青い回遊|acuario|251|Manchō
lila|라일락 버스정류장|하루무늬|느린 편지|lila|207|Raillak beoseu jeongnyujang
lila2|답장|하루무늬|느린 편지|cerezo|184|Dapjang
azotea|Azotea a las tres|Las Persianas|Hora de la siesta|azotea|226|
azotea2|Se vende sombra|Las Persianas|Hora de la siesta|persiana|178|
aurora|Red de media tensión|Turbina|Subestación|aurora|438|
aurora2|Transformador|Turbina|Subestación|aurora|391|
iman|Polo sur|Turbina|Imán|iman|367|
musgo|Musgo|Inés Oro|Umbría|musgo|203|
musgo2|Lo que crece sin que lo mires|Inés Oro|Umbría|musgo|241|
vidrio|온실|유리정원|온실|vidrio|217|Onsil
vidrio2|깨진 화분|유리정원|온실|vidrio|196|Kkaejin hwabun
oleaje|夕凪|折原みどり|水面|oleaje|288|Yūnagi
oleaje2|石を投げる|折原みどり|水面|estanque|232|Ishi o nageru
norte|North by Northwest-ish|Marlow & the Slow Boats|Cold Harbour|norte|211|
norte2|Foghorn Etiquette|Marlow & the Slow Boats|Cold Harbour|norte|245|
mercurio|Mercurio|Nadia Ferrán|Azogue|mercurio|188|
mercurio2|Termómetro roto|Nadia Ferrán|Azogue|mercurio|209|
faro3|Every Nine Seconds|The Paper Lighthouse|Letters to Everyone|faro|267|
faro4|Dear Whoever Finds the Bottle|The Paper Lighthouse|Letters to Everyone|faro|294|
nube3|入道雲と自転車|ひかりの庭|入道雲|nube|205|Nyūdōgumo to jitensha
nube4|八月三十二日|ひかりの庭|入道雲|nube|263|Hachigatsu sanjūni-nichi
bokeh2|종점|오선지|막차|bokeh|228|Jongjeom
clavel2|Mantón|Coplas del Patio|Clavel reventón|clavel|197|
clavel3|Que no me riegues las macetas|Coplas del Patio|Clavel reventón|clavel|174|
eclipse2|Penumbra|CAL|Umbra|eclipse|512|
marmol2|Peldaño|Inés Oro|Mármol tibio|marmol|183|
azulejo3|Patio de luces|Conjunto Azulejo|Medianera|azulejo|161|
tinta2|Curva de nivel|Ola Menor|Mapas|tinta|148|`.split('\n').forEach(l=>{const [id,t,a,al,p,d,lect]=l.split('|');const s={id,t,a,al,p,dur:+d};if(lect)s.lect=lect;S[id]=s;CANCIONES.push(s)});
/* Más canciones inventadas, combinando palabras, para que una lista de 212 tenga 212 canciones distintas */
const mz=(a,b,f)=>{const o=[];const n=a.length,m=b.length;for(let k=0;k<n*m;k++)o.push(f(a[k%n],b[(Math.floor(k/n)+(k%n)*3)%m]));return[...new Map(o.map(x=>[x[0],x])).values()]};
const P2=t=>t.split(' ').map(x=>x.split('/'));
const GEN=[['ja',['acuario','nube','estanque','oleaje','coral'],mz(P2('夜/Yoru 夏/Natsu 雨/Ame 星/Hoshi 朝/Asa 海/Umi 冬/Fuyu 風/Kaze 駅/Eki 月/Tsuki 昨日/Kinō 屋上/Okujō 隣/Tonari 最後/Saigo 秘密/Himitsu'),P2('手紙/tegami 線路/senro 窓/mado 地図/chizu 電話/denwa 階段/kaidan 傘/kasa 切符/kippu 写真/shashin 自転車/jitensha 時計/tokei 約束/yakusoku 鍵/kagi 灯/akari'),(a,b)=>[a[0]+'の'+b[0],a[1]+' no '+b[1]])],
['ko',['cerezo','bokeh','prisma','lila','vidrio'],mz(P2('여름/Yeoreum 겨울/Gyeoul 새벽/Saebyeok 바다/Bada 골목/Golmok 옥상/Oksang 첫눈/Cheonnun 봄/Bom 어제/Eoje'),P2('편지/pyeonji 창문/changmun 우산/usan 지도/jido 계단/gyedan 전화/jeonhwa 기차/gicha 노래/norae'),(a,b)=>[a[0]+' '+b[0],a[1]+' '+b[1]])],
['es',['persiana','cobre','clavel','marmol','azulejo','azotea','musgo','mercurio','eclipse'],mz('Calle,Patio,Verano,Balcón,Lunes,Siesta,Farola,Portal,Domingo,Ascensor,Tormenta,Merienda'.split(','),'sin prisa,de guardia,a medias,en obras,de nadie,con eco,al revés,por teléfono,de vuelta,para dos,a oscuras'.split(','),(a,b)=>[a+' '+b])],
['en',['faro','marea','norte','aurora','moire','tinta'],mz('Paper,Second,Quiet,Borrowed,Winter,Harbour,Copper,Empty,Slow'.split(','),'Morning,Postcard,Platform,Weather,Ladder,Window,Signal,Garden,Goodbye'.split(','),(a,b)=>[a+' '+b])]];
const base=Object.fromEntries(CANCIONES.filter(s=>s.p).reverse().map(s=>[s.p,s])),fuera=new Set(['musgo2','vidrio2','oleaje2','norte2','mercurio2','iman','norte','coral2']),gen={};let g=0;
for(const [i,ps,ts] of GEN)gen[i]=ts.map(([t,lect],k)=>{const b=base[ps[(k*7+Math.floor(k/ps.length))%ps.length]];const s={id:'g'+g,t,a:b.a,al:k%3==1?'':b.al,p:b.p,dur:148+(g*53)%137,baj:g%3!=0};if(lect)s.lect=lect;if(g%9==4){fuera.add(s.id);s.baj=0}g++;S[s.id]=s;CANCIONES.push(s);return s});
/* Un solo «color» por portada, como en la app: #rrggbb claro, válido para texto sobre fondo oscuro */
const hex=(L,C,h)=>{const a=C*Math.cos(h*Math.PI/180),b=C*Math.sin(h*Math.PI/180),l=(L+.3963377774*a+.2158037573*b)**3,m=(L-.1055613458*a-.0638541728*b)**3,s=(L-.0894841775*a-1.291485548*b)**3;return'#'+[4.0767416621*l-3.3077115913*m+.2309699292*s,-1.2684380046*l+2.6097574011*m-.3413193965*s,-.0041960863*l-.7034186147*m+1.707614701*s].map(v=>{v=Math.max(0,Math.min(1,v));v=v<=.0031308?12.92*v:1.055*v**(1/2.4)-.055;return Math.round(v*255).toString(16).padStart(2,'0')}).join('')};
const colores={};const color=s=>colores[s.p||s.id]??=(()=>{const c=s.p?COLORES[s.p]:{h:s.h,c:s.cc};return hex(.8,Math.min(c.c,.12),c.h)})();
const todas=()=>Api.vacia?[]:CANCIONES.filter(s=>!fuera.has(s.id));
/* las listas: con los temas elegidos delante y el resto detrás hasta su número */
const cont={};let uid=0;const mete=id=>({uid:'u'+uid++,s:typeof id=='string'?S[id]:id});
const GUSTO={openings:['ja'],lluvia:['ko'],padre:['es'],jueves:['es','ja'],verano:['es','en','ja'],estudio:['en'],gym:['en','es'],raras:['ko','ja'],coche:['en','ko','es']};
const deLista=id=>cont[id]??=(()=>{const l=LISTAS.find(x=>x.id==id);if(!l)return[];const o=l.cs.map(i=>S[i]);const f=(GUSTO[id]||['en']).map(i=>gen[i]);for(let k=0,z=(l.num*7)%23;o.length<l.num&&k<900;k++){const x=f[k%f.length],s=x[(z+Math.floor(k/f.length))%x.length];if(s&&!o.includes(s))o.push(s)}l.num=o.length;l.min=Math.round(o.reduce((a,s)=>a+s.dur,0)/60);return o.map(mete)})();
const nueva=(n,ids=[])=>{const l={id:'l'+Date.now(),n,cs:ids.slice(0,1),num:ids.length,min:0,hace:'ahora'};cont[l.id]=ids.map(mete);LISTAS.unshift(l);return l};
/* sugerencias: canciones que no están en la biblioteca, una por portada */
const nuevas=(...is)=>{const o=[];for(const i of is){const v=new Set();for(const s of gen[i])if(fuera.has(s.id)&&!v.has(s.p)){v.add(s.p);o.push(s.id)}}return o};
const albumes=()=>{const m=new Map();for(const s of todas()){if(!s.al)continue;const k=s.al+'·'+s.a;(m.get(k)||m.set(k,{id:k,n:s.al,a:s.a,cs:[]}).get(k)).cs.push(s)}return[...m.values()]};
const album=k=>{const [n,a]=k.split('·');return{id:k,n,a,cs:CANCIONES.filter(s=>s.al==n&&s.a==a)}};
const artistas=()=>{const m=new Map();for(const s of todas())if(s.p)(m.get(s.a)||m.set(s.a,{n:s.a,cs:[]}).get(s.a)).cs.push(s);return[...m.values()]};
const norm=s=>s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'');
const alias={'ひかりの庭':'hikari no niwa','유리정원':'yuri jeongwon','하루무늬':'haru munui','ミナミ電波':'minami denpa','折原みどり':'orihara midori','오선지':'oseonji'};
const casa=(q,...t)=>{const x=norm(t.join(' '));return norm(q.trim()).split(/\s+/).every(p=>x.includes(p))};
const busca=q=>{const c=CANCIONES.filter(s=>casa(q,s.t,s.a,s.al,s.lect||'',alias[s.a]||'')||/nube/.test(q)&&s.p=='nube');const al=[],vis=new Set();for(const s of c)if(vis.size<12&&s.al&&!vis.has(s.al)){vis.add(s.al);al.push(album(s.al+'·'+s.a))}const ar=[...new Set(c.map(s=>s.a))].filter(a=>a!='Archivo propio').map(n=>({n,cs:CANCIONES.filter(s=>s.a==n)}));
 return{canciones:c.slice(0,60),albumes:al,artistas:ar,videos:c.slice(0,6).map(s=>({...s,video:1})),listas:Api.vacia?[]:LISTAS.filter(l=>casa(q,l.n,l.lect||''))}};
const Api={vacia:false,color,todas,albumes,album,artistas,artista:n=>({n,cs:CANCIONES.filter(s=>s.a==n)}),busca,deLista,mete,nueva,alias,todasLas:CANCIONES,
 listas:()=>Api.vacia?[]:LISTAS,lista:id=>LISTAS.find(l=>l.id==id),
 busquedas:[{id:1,q:'hikari no niwa',s:S.nube},{id:2,q:'polígono 7',s:S.moire},{id:3,q:'유리정원',s:null},{id:4,q:'coplas del patio',s:S.clavel},{id:5,q:'lo de la nube',s:null},{id:6,q:'the paper lighthouse live',s:S.faro},{id:7,q:'medianera',s:S.azulejo},{id:8,q:'minami denpa',s:null}],
 home(){const v=Api.vacia;return{searches:v?[]:Api.busquedas.slice(0,12),
  heard:v?[]:[{type:'playlist',l:Api.lista('coche'),at:'anoche'},{type:'playlist',l:Api.lista('openings'),at:'hoy'},{type:'album',al:Api.album('Hora de la siesta·Las Persianas'),at:'ayer'},{type:'playlist',l:Api.lista('estudio'),at:'ayer'},{type:'song',s:S.faro,at:'hoy'},{type:'album',al:Api.album('느린 편지·하루무늬'),at:'el jueves'},{type:'song',s:S.maqueta,at:'el jueves'},{type:'playlist',l:Api.lista('verano'),at:'la semana pasada'},{type:'song',s:S.oleaje,at:'la semana pasada'},{type:'album',al:Api.album('Umbra·CAL'),at:'la semana pasada'}],
  most_heard:v?[]:['acuario','persiana','faro','cobre','nube4','bokeh','clavel3','prisma','marea','aurora','estanque','azulejo'].map(i=>S[i]),
  suggestions:v?[[null,['marmol','norte','vidrio','musgo2','mercurio2','coral','iman','oleaje2']]]:[[S.acuario,['oleaje2','coral2',...nuevas('ja')].slice(0,9)],[S.cobre,['mercurio2','musgo2','iman',...nuevas('es')].slice(0,10)],[S.prisma,['vidrio2',...nuevas('ko'),...nuevas('en')].slice(0,9)]],hace:'hace 3 horas',refreshing:false}},
 bajadas:{pausa:false,problema:null,usado:6.4,libre:212,items:[{s:S.nube4,e:'baja',v:.38,mb:4.6},{s:S.nube3,e:'cola'},{s:S.oleaje,e:'cola'},{s:S.lila,e:'cola'},{s:S.eclipse2,e:'fallo',por:'YouTube ya no tiene este vídeo'},...['acuario','coral','acuario2','persiana','azotea','azotea2','persiana2','cobre','cobre2','bokeh','tinta','tinta2'].map(i=>({s:S[i],e:'hecha',mb:3+S[i].dur/60}))]},
 revisar:[{id:1,lista:'Karaoke de los jueves',de:{t:'Quedate donde estabas',a:'Persianas',dur:214},c:[['persiana','96 % de parecido'],['azotea','Misma voz, otro título']]},{id:2,lista:'Karaoke de los jueves',de:{t:'Everything I Meant… (Live)',a:'Paper Lighthouse',dur:342},c:[['faro','Directo, 5:42'],['faro3','De estudio, 4:27'],['faro4','De estudio, 4:54']]},{id:3,lista:'Karaoke de los jueves',de:{t:'종점 (inst.)',a:'오선지',dur:226},c:[['bokeh2','Con voz, 3:48']]}],
 salidas:['Predeterminada de Windows','Auriculares (WH-1000)','Altavoces (Realtek)']};
for(const l of LISTAS)deLista(l.id);window.Api=Api;
})();
