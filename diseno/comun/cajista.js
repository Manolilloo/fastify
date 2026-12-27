// Cajista: ajusta el ancho de letra de cada renglón para que llene su línea (tipografía GS Flex)
window.Cajista=(()=>{const $$=(q,e=document)=>[...e.querySelectorAll(q)];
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

return{mide,ancho,ajusta,compon}})();
