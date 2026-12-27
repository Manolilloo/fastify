// Datos inventados para los prototipos: ni artistas, ni canciones, ni letras son reales.
(()=>{
// Retoques a mano: el tono que se recuerda de la portada no siempre es el que más ocupa
Object.assign(COLORES.faro,{h:205,c:.075,h2:88,c2:.13});Object.assign(COLORES.acuario,{h2:15,c2:.09});Object.assign(COLORES.nube,{h2:85,c2:.07});Object.assign(COLORES.estanque,{h2:140,c2:.1});
const c=(id,t,a,al,p,dur,x={})=>({id,t,a,al,p,dur,...x});
const CANCIONES=[
c('acuario','夜の水族館','ミナミ電波','青い回遊','acuario',228,{lect:'Yoru no suizokukan',letra:'acuario'}),
c('cerezo','벚꽃 우체국','하루무늬','느린 편지','cerezo',201,{lect:'Beotkkot ucheguk',letra:'cerezo'}),
c('persiana','Domingo sin nadie','Las Persianas','Hora de la siesta','persiana',214,{letra:'persiana'}),
c('faro','Everything I Meant to Tell You Before the Last Train Left the Station and Took the Whole Summer With It (Live at the Old Observatory)','The Paper Lighthouse','Letters to Everyone','faro',342,{letra:'faro'}),
c('nube','明日、天気になれ','ひかりの庭','入道雲','nube',187,{lect:'Ashita, tenki ni nare',letra:'nube'}),
c('cobre','Cobre','Nadia Ferrán','Metal blando','cobre',196),
c('bokeh','심야버스','오선지','막차','bokeh',239,{lect:'Simya beoseu'}),
c('moire','Polígono 7','Turbina','Turbina','moire',402,{instr:true}),
c('tinta','Cartografía de nada','Ola Menor','Mapas','tinta',171,{instr:true}),
c('clavel','A la vera del lavadero','Coplas del Patio','Clavel reventón','clavel',233),
c('estanque','雨粒のワルツ','折原みどり','水面','estanque',264,{lect:'Amatsubu no warutsu',instr:true}),
c('marea','Low Tide Radio','Marlow & the Slow Boats','Low Tide Radio','marea',208,{letra:'marea'}),
c('prisma','별자리','유리정원','별자리','prisma',222,{lect:'Byeoljari'}),
c('marmol','Mármol tibio','Inés Oro','Mármol tibio','marmol',190),
c('eclipse','Tormenta de cal','CAL','Umbra','eclipse',377),
c('azulejo','Medianera','Conjunto Azulejo','Medianera','azulejo',158),
c('maqueta','Maqueta 3 (grabación del móvil)','Archivo propio','',null,94,{h:70,cc:.07}),
c('acuario2','泡の手紙','ミナミ電波','青い回遊','acuario',205,{lect:'Awa no tegami'}),
c('nube2','線路のむこう','ひかりの庭','入道雲','nube',243,{lect:'Senro no mukō'}),
c('faro2','Lamp Oil','The Paper Lighthouse','Letters to Everyone','faro',181),
c('cobre2','Alambre','Nadia Ferrán','Metal blando','cobre',173),
c('prisma2','유리정원','유리정원','별자리','prisma',215,{lect:'Yurijeongwon'}),
c('persiana2','Toldo verde','Las Persianas','Hora de la siesta','persiana',199),
c('azulejo2','Segundo izquierda','Conjunto Azulejo','Medianera','azulejo',144)];
const S=Object.fromEntries(CANCIONES.map(s=>[s.id,s]));
const l=(id,n,cs,num,x={})=>({id,n,cs,num,min:Math.round(num*3.55),...x});
const LISTAS=[
l('coche','Madrugada en coche',['bokeh','eclipse','faro','acuario','cobre','marea'],64,{hace:'anoche'}),
l('openings','オープニング全部',['nube','acuario','estanque','nube2','acuario2'],212,{lect:'Todos los openings',hace:'hoy'}),
l('estudio','Estudiar sin letra',['tinta','estanque','moire'],38,{hace:'ayer'}),
l('jueves','Karaoke de los jueves',['persiana','clavel','azulejo','marea','persiana2'],51,{hace:'el jueves'}),
l('lluvia','비 오는 날',['cerezo','bokeh','prisma','prisma2'],47,{lect:'Días de lluvia',hace:'hace 3 días'}),
l('gym','Gimnasio',['moire','clavel','cobre2','eclipse'],29,{hace:'hace 4 días'}),
l('verano','El verano que no fuimos a ningún sitio pero lo pasamos bien igual',['marea','azulejo','nube','marmol','azulejo2'],118,{hace:'la semana pasada'}),
l('raras','Raras',['eclipse','prisma','marmol'],17,{hace:'la semana pasada'}),
l('padre','Las de mi padre',['clavel','persiana','marea'],93,{hace:'en noviembre'}),
l('nuevas','Por escuchar',['marmol','cerezo','tinta'],8,{hace:'en noviembre'})];
const SUGERENCIAS=[['marmol','Porque escuchas a Nadia Ferrán'],['prisma','Nuevo de 유리정원'],['azulejo','Suena mucho en tus jueves'],['estanque','Para estudiar sin letra'],['eclipse','Parecido a Turbina'],['cerezo','Sin escuchar desde abril']];
const BUSCADO=['hikari no niwa','polígono 7','유리정원','coplas del patio','lo de la nube','the paper lighthouse live'];

/* Letras: | separa trozos cantados, [ ] la lectura. sync: word, line o none */
const L={
acuario:{sync:'word',idioma:'ja',e:[
['硝子[ガラス]の|向[む]こうで|街[まち]が|眠[ねむ]る','garasu no|mukō de|machi ga|nemuru'],
['青[あお]い|灯[あか]りが|頬[ほお]に|揺[ゆ]れて','aoi|akari ga|hō ni|yurete'],
['君[きみ]の|名前[なまえ]を|泡[あわ]に|変[か]えた','kimi no|namae o|awa ni|kaeta'],
['届[とど]く|前[まえ]に|消[き]えてしまう','todoku|mae ni|kiete shimau'],
['息[いき]を|止[と]めて|あと|三秒[さんびょう]','iki o|tomete|ato|sanbyō']],
r:[['泳[およ]いで|泳[およ]いで|朝[あさ]の|手前[てまえ]まで','oyoide|oyoide|asa no|temae made'],
['夜[よる]の|水族館[すいぞくかん]に|ふたりだけ','yoru no|suizokukan ni|futari dake'],
['出口[でぐち]の|地図[ちず]は|濡[ぬ]れたままで','deguchi no|chizu wa|nureta mama de'],
['それでも|いいと|笑[わら]っていた','soredemo|ii to|waratte ita']],
e2:[['海月[くらげ]の|傘[かさ]に|雨[あめ]は|降[ふ]らない','kurage no|kasa ni|ame wa|furanai'],
['時計[とけい]だけが|陸[りく]を|歩[ある]く','tokei dake ga|riku o|aruku'],
['忘[わす]れものは|ひとつ|きみの|影[かげ]','wasuremono wa|hitotsu|kimi no|kage']]},
cerezo:{sync:'line',idioma:'ko',e:[['느린 편지를 한 장 부쳤어','neurin pyeonjireul han jang buchyeosseo'],['주소는 그냥 봄이라고 적고','jusoneun geunyang bomirago jeokgo'],['우표 대신 꽃잎을 붙이면','upyo daesin kkochipeul buchimyeon'],['바람이 알아서 데려다줄까','barami araseo deryeodajulkka']],
r:[['사월의 우체국은 문을 닫지 않아','saworui uchegugeun muneul datji ana'],['네 대답이 늦어도 괜찮아','ne daedabi neujeodo gwaenchana'],['분홍빛 창구에 앉아','bunhongbit changgue anja'],['나는 오늘도 번호표를 뽑아','naneun oneuldo beonhopyoreul ppoba']],
e2:[['도장 소리가 비처럼 내리고','dojang soriga bicheoreom naerigo'],['내 이름만 자꾸 번지네','nae ireumman jakku beonjine']]},
persiana:{sync:'word',idioma:'es',e:[['Baja la persiana,|que entra demasiado'],['el domingo|por las rendijas'],['Sobre la mesa|dos vasos'],['y uno no lo ha tocado nadie'],['He puesto a secar tu nombre'],['entre camisas que no son mías']],
r:[['Quédate donde estabas'],['que ya muevo yo la casa'],['Quédate donde estabas'],['a las cinco de la tarde']],
e2:[['Hay un ventilador diciendo que no'],['con toda la paciencia del mundo'],['La sombra hace rayas'],['y yo hago como que duermo']]},
faro:{sync:'word',idioma:'en',e:[['I had a sentence folded in my coat'],['It knew the platform better than I did'],["Somebody's radio was losing the weather"],['and the clock was polite about it']],
r:[['Everything I meant to tell you'],['is still sitting by the window'],['counting all the yellow houses'],['in the wrong direction home']],
e2:[['The lighthouse has no one to write to'],['so it writes to everyone'],['Every nine seconds'],['the same white word']]},
nube:{sync:'word',idioma:'ja',e:[['靴[くつ]を|飛[と]ばして|占[うらな]った','kutsu o|tobashite|uranatta'],['裏[うら]なら|雨[あめ]でも|行[い]こう','ura nara|ame demo|ikō'],['入道雲[にゅうどうぐも]の|てっぺんに|旗[はた]を','nyūdōgumo no|teppen ni|hata o'],['僕[ぼく]らの|夏[なつ]は|まだ|途中[とちゅう]','bokura no|natsu wa|mada|tochū']],
r:[['明日[あした]|天気[てんき]に|なれ|なれ','ashita|tenki ni|nare|nare'],['なれなくたって|走[はし]るから','narenakutatte|hashiru kara']],
e2:[['水[みず]たまりを|ひとつ|空[そら]と|数[かぞ]えて','mizutamari o|hitotsu|sora to|kazoete'],['虹[にじ]の|根元[ねもと]で|待[ま]っている','niji no|nemoto de|matte iru']]},
marea:{sync:'none',idioma:'en',e:[['The tide went out and left the radio on'],['Nobody came to turn it down'],['There was a song about a kitchen'],['in a town without a sea']],r:[['Slow boat, slow boat'],['take the long way round']],e2:[['The gulls had learned the chorus'],['by the time the batteries went']]}};
const silabas=t=>/[ぁ-んァ-ヶ一-龠]/.test(t)?t.length*1.15:/[가-힣]/.test(t)?t.replace(/\s/g,'').length:(t.match(/[aeiouáéíóúüy]+/gi)||[1]).length;
function montar(k,dur){const d=L[k];if(!d)return null;let t=11;const out=[];
 const lin=([tx,lat])=>{const lats=lat?lat.split('|'):[];let tro=tx.split('|');
  if(!/\[/.test(tx)&&d.idioma!='ja')tro=tro.join(' ').split(' ');
  const w=tro.map((x,i)=>{const piezas=[];x.replace(/([^\[\]]*?)([一-龠々]+)\[([^\]]+)\]|([^\[\]]+)/g,(m,a,b,r,z)=>{if(b){if(a)piezas.push({b:a});piezas.push({b,r})}else piezas.push({b:z})});const plano=piezas.map(p=>p.r||p.b).join('');return{piezas,x:piezas.map(p=>p.b).join(''),lat:lats[i],n:Math.max(1,silabas(plano))}});
  const n=w.reduce((a,b)=>a+b.n,0);const D=Math.max(2.1,n*.27);const ini=t;let q=t;for(const p of w){p.t0=q;q+=D*p.n/n;p.t1=q-.02}
  out.push({t0:ini,t1:t+D,w,x:w.map(p=>p.x).join(d.idioma=='ja'?'':' '),lat:d.idioma=='ko'?lat:lat&&lats.join(' ')});t+=D+.65};
 const blo=b=>{b.forEach(lin);t+=1.4};blo(d.e);blo(d.r);t+=9;blo(d.e2);blo(d.r);if(t<dur-45){t+=12;blo(d.r)}
 return{sync:d.sync,idioma:d.idioma,l:out}}
for(const s of CANCIONES){if(s.letra)s.L=montar(s.letra,s.dur)}
const vista=(t,p,n)=>p?`../comun/portadas/${p}${n?'-p':''}.webp`:null;
window.DATOS={CANCIONES,S,LISTAS,SUGERENCIAS,BUSCADO,img:(s,peq)=>vista(0,s.p,peq),color:s=>s.p?COLORES[s.p]:{h:s.h,c:s.cc,h2:s.h+40,c2:s.cc,luz:.3},mmss:t=>{t=Math.max(0,Math.floor(t));return Math.floor(t/60)+':'+String(t%60).padStart(2,'0')},horas:m=>m<60?m+' min':Math.floor(m/60)+' h '+(m%60?m%60+' min':'')};
})();
