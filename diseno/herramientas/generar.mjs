// Regenera ../comun/portadas y ../comun/colores.js. Uso: node generar.mjs <ruta a cdp.mjs>
import {writeFileSync} from 'node:fs';import {pathToFileURL} from 'node:url';import {join} from 'node:path';
const {navegador}=await import(pathToFileURL(process.argv[2]));const aqui=import.meta.dirname;const n=await navegador();
const p=await n.abrir(pathToFileURL(join(aqui,'portadas.html')).href,1240,1240);for(let i=0;i<100&&!await p.js('window.listo');i++)await p.esperar(200);
const e=await p.js('window.error');if(e)console.log(e);const s=await p.js('salida');const col={};
for(const k in s){for(const t of ['g','p'])writeFileSync(join(aqui,`../comun/portadas/${k}${t=='p'?'-p':''}.webp`),Buffer.from(s[k][t].split(',')[1],'base64'));col[k]=s[k].color}
writeFileSync(join(aqui,'../comun/colores.js'),'// Lo escribe herramientas/generar.mjs\nwindow.COLORES='+JSON.stringify(col,null,1).replace(/\n\s{2,}/g,' ').replace(/\n \}/g,' }')+';\n');
if(process.argv[3])await p.foto(process.argv[3]);console.log(Object.keys(s).length,p.errores);await n.cerrar();
