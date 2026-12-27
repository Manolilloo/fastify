// CRISTAL ACANALADO: cada estría es una lente que repite un trozo de la imagen. Se pinta una vez en un lienzo.
// No lee píxeles, así que vale con portadas de internet. «relieve» va de 0 (casi liso) a 1 (muy marcado).
(()=>{
const fotos=new Map();const foto=src=>fotos.get(src)||fotos.set(src,new Promise(r=>{const i=new Image();i.onload=()=>r(i);i.onerror=()=>r(null);i.src=src})).get(src);
async function acanala(cv,s,{estria,relieve=.35,borroso=1,escala=1,tapa=1}){const an=Math.max(2,Math.ceil(cv.clientWidth*escala)),al=Math.max(2,Math.ceil(cv.clientHeight*escala));const turno=cv._t=(cv._t||0)+1;estria*=escala;
 const t=document.createElement('canvas');t.width=an;t.height=al;const y=t.getContext('2d');const i=s?.p?await foto(DATOS.img(s)):null;if(turno!==cv._t)return;
 if(i){const e=Math.max(an/i.width,al/i.height)*1.05,w=i.width*e,h=i.height*e;if(borroso)y.filter=`blur(${borroso*escala}px)`;y.drawImage(i,(an-w)/2,(al-h)/2,w,h);y.filter='none'}else{const h=s?.h??260,c=s?s.cc||.05:.02;const g=y.createLinearGradient(0,0,an,al);[[0,.5],[.35,.26],[.62,.42],[1,.2]].forEach(([p,l])=>g.addColorStop(p,`oklch(${l} ${c} ${h+p*30})`));y.fillStyle=g;y.fillRect(0,0,an,al)}
 // lo muy claro se limita aquí: el texto blanco se lee igual sobre una portada blanca que sobre una negra
 if(tapa){y.globalCompositeOperation='multiply';y.fillStyle=`rgb(${Array(3).fill(Math.round(255-70*tapa)).join()})`;y.fillRect(0,0,an,al);y.globalCompositeOperation='darken';y.fillStyle=`rgba(${Array(3).fill(Math.round(255-105*tapa)).join()},.85)`;y.fillRect(0,0,an,al);y.globalCompositeOperation='source-over'}
 cv.width=an;cv.height=al;const x=cv.getContext('2d'),n=6,am=estria*(.25+2.6*relieve),a1=.35+.65*relieve;
 for(let a=0;a<an;a+=estria){for(let k=0;k<n;k++){const u=(k+.5)/n*2-1,sx=Math.max(0,Math.min(an-estria/n-1,a+(k+.5)*estria/n-Math.sin(u*1.35)*am*.5-estria/n/2));x.drawImage(t,sx,0,estria/n,al,a+k*estria/n,0,estria/n+.6,al)}
  const g=x.createLinearGradient(a,0,a+estria,0);g.addColorStop(0,`rgb(0 0 0/${.3*a1})`);g.addColorStop(.1,`rgb(255 255 255/${.22*a1})`);g.addColorStop(.32,'rgb(255 255 255/.03)');g.addColorStop(.75,`rgb(0 0 0/${.08*a1})`);g.addColorStop(1,`rgb(0 0 0/${.32*a1})`);x.fillStyle=g;x.fillRect(a,0,estria+.5,al)}}
window.acanala=acanala;
})();
