// PREFERENCIAS: lo que el usuario personaliza. C.pon(clave,valor) guarda y lo aplica en todas partes a la vez.
(()=>{
const {raiz,est,lee,guarda}=App;
const DEF={color:'portada',tono:'255',velo:'.62',relieve:'.38',tipo:'normal',tam:'1',densidad:'normal',furigana:'1',romaji:'1',ahorro:'',letrero:'cristal',cache:'500',bandeja:'1',previa:'1',salida:'0',retraso:'0'};
const aj=C.aj={};for(const k in DEF)aj[k]=lee('c-'+k,DEF[k]);aj.ahorro=lee('ahorro','');
const aplica={color:()=>C.color?.(),tono:()=>C.color?.(),velo:()=>raiz.style.setProperty('--velo',aj.velo),relieve:()=>{},tipo:()=>raiz.dataset.tipo=aj.tipo,tam:()=>raiz.style.setProperty('--cantada',aj.tam),densidad:()=>raiz.dataset.densidad=aj.densidad,furigana:()=>raiz.classList.toggle('sinruby',!aj.furigana),romaji:()=>raiz.classList.toggle('sinlat',!aj.romaji),ahorro:()=>App.consumo(!!aj.ahorro),letrero:()=>raiz.dataset.letrero=aj.letrero};
for(const k in aplica)aplica[k]();
let t;C.pon=(k,v)=>{if(k=='mov')return document.querySelector(`#prueba [data-mov=${v}]`)?.click();if(typeof v=='boolean')v=v?'1':'';aj[k]=String(v);if(k!='ahorro')guarda('c-'+k,aj[k]);aplica[k]?.();if(k=='relieve'||k=='ahorro'){clearTimeout(t);t=setTimeout(()=>{C.fondo();C.placas()},90)}if(/furi|roma|tam|tipo|letrero/.test(k))App.di('letra');if(k=='densidad')App.di('medida');App.di('ajuste',k)};
C.porDefecto=()=>{for(const k of ['color','tono','velo','relieve','tipo','tam','densidad','furigana','romaji'])C.pon(k,DEF[k])};
})();
