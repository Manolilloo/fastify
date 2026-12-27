// ARRANQUE. Los archivos de esta carpeta se cargan en el orden de index.html.
(()=>{
const {$,on,raiz}=App,q=new URLSearchParams(location.search);raiz.dataset.estado='';raiz.dataset.red=1;
// el Prototipo vive en el motor: su menú se completa antes de arrancar los colores
const a=App.arranca;C.arranca=()=>{C.ir(q.get('r')||'inicio');a('2-cristal');C.quien();C.placas();C.pon('letrero',q.get('letrero')||'cristal');C.menuPrototipo();if(q.get('sit'))C.situacion(q.get('sit'));if(q.get('q'))C.busca(q.get('q'));if(q.get('cola'))C.verCola(true);if(q.get('mini')){C.verMini(true);if(q.get('mini')=='fina')C.HACER.fina()}};
on('fuentes',()=>C.placas());C.arranca();
})();
