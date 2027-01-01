// Las ondas de detrás de la portada: cuatro capas de luz que nacen en su borde, sea tarjeta o disco, y se deshacen hacia fuera.
// Son olas redondas e iguales, repartidas desde el centro: los bajos mueven las de abajo y lo agudo las de arriba. Cortas y pegadas a propósito: mandan la letra y la portada.
import type { Tone } from "./palette";
import { lit } from "./palette";

export const PARTS = 7, LAYERS = 4;
/** Lo que se retrasa cada capa: la de delante va con la música y las de atrás la siguen. */
export const LAG = [0, 55, 115, 185];
const VERT = "attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}";
const FRAG = `precision highp float;
uniform vec2 size;uniform vec4 box;uniform float round_,reach,time,px,glow,gap;uniform float v[${PARTS * LAYERS}];uniform vec3 hot[${LAYERS}],cold[${LAYERS}];
float hash(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
void main(){
  vec2 p=vec2(gl_FragCoord.x,size.y-gl_FragCoord.y)/px-box.xy;
  vec2 q=abs(p)-box.zw+round_;
  float d=length(max(q,0.))+min(max(q.x,q.y),0.)-round_;
  // Lejos no llega la luz, y más adentro la tapa la portada.
  if(d>reach*1.5||d<-36.){gl_FragColor=vec4(0.);return;}
  // Todas las olas salen del centro de la portada y están repartidas por igual en su borde, las mismas a un lado que al otro.
  vec2 e=p/max(max(abs(p.x)/box.z,abs(p.y)/box.w),1e-4);e.x=abs(e.x);
  float whole=2.*(box.z+box.w),s=e.y>box.w-.5?e.x:e.y<.5-box.w?whole-e.x:box.z+box.w-e.y;
  if(round_>min(box.z,box.w)-1.){whole=3.14159*box.z;s=atan(abs(p.x),p.y)*box.z;}
  float n=floor(whole/gap+.5),x=s/whole*n,u=clamp(s/whole,0.,1.);
  vec3 c=vec3(0.);
  for(int i=0;i<${LAYERS};i++){
    // Lo que suena en ese punto del borde: de los bajos, abajo en el centro, a lo agudo, arriba.
    float near=0.,all=0.;
    for(int k=0;k<${PARTS};k++){float a=v[i*${PARTS}+k];all+=a;near+=a*(1.-smoothstep(0.,1.,abs(u*${PARTS - 1}.-float(k))));}
    float f=float(i),h=reach*(.1+mix(all/${PARTS}.,near,.5)*(.8+f*.12))*(.7-.3*cos(6.28318*x+f*.16*sin(time*.5)))*(1.+f*.16)+reach*(.16+f*.06);
    float q=max(d,0.)/max(h,.5);
    // Cada ola nace con luz y se deshace hasta la nada, con el borde un poco marcado.
    c+=mix(hot[i],cold[i],smoothstep(0.,.8,q))*(smoothstep(1.,.5,q)*.3+pow(max(1.-q,0.),1.3)*.55)*(1.-f*.17);
  }
  // Hacia dentro, por detrás de la portada, se apaga enseguida.
  c*=exp(min(d,0.)/26.);
  c=1.-exp(-c*1.1*glow);
  c=pow(c,vec3(1./2.2));
  float w=smoothstep(0.,.5,max(c.r,max(c.g,c.b)));
  c*=mix(.0,1.,w);
  c+=(hash(gl_FragCoord.xy+fract(time))-.5)/170.*w;
  gl_FragColor=vec4(c,max(c.r,max(c.g,c.b)));
}`;

export type Box = { x: number; y: number; w: number; h: number; r: number };
export type Look = { box: Box; reach: number; /** Cuánta luz dan, de 0 a 1. */ glow: number; /** Lo que separa una ola de la siguiente. */ gap: number; time: number; values: Float32Array };

export class Waves {
  private gl: WebGLRenderingContext | null = null;
  private at: Record<string, WebGLUniformLocation | null> = {};
  private inks = new Float32Array(LAYERS * 6);
  ok = false;
  constructor(private cv: HTMLCanvasElement) {
    cv.addEventListener("webglcontextlost", (e) => { e.preventDefault(); this.ok = false; });
    cv.addEventListener("webglcontextrestored", () => this.build());
    this.build();
  }
  private build() {
    const gl = (this.gl ??= this.cv.getContext("webgl", { alpha: true, antialias: false, depth: false, stencil: false, powerPreference: "low-power" }));
    if (!gl) return;
    const prog = gl.createProgram()!;
    for (const [kind, text] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]] as const) {
      const s = gl.createShader(kind)!;
      gl.shaderSource(s, text);
      gl.compileShader(s);
      gl.attachShader(prog, s);
    }
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return console.warn("Las ondas no compilan", gl.getAttachedShaders(prog)?.map((s) => gl.getShaderInfoLog(s)).join(" "));
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.bindAttribLocation(prog, 0, "a");
    gl.vertexAttribPointer(gl.getAttribLocation(prog, "a"), 2, gl.FLOAT, false, 0, 0);
    for (const n of ["size", "box", "round_", "reach", "time", "px", "glow", "gap", "v", "hot", "cold"]) this.at[n] = gl.getUniformLocation(prog, n);
    this.ok = true;
  }
  /** `k`: de los colores de ahora (0) a los nuevos (1). */
  ink(tones: [Tone, Tone, Tone], k: number) {
    // Un amarillo oscuro es un verde sucio: según baja la luz se va al naranja.
    const warm = (h: number, l: number) => { const d = ((h % 360) + 360) % 360; return d > 48 && d < 128 ? d - (d - 42) * Math.min(1, Math.max(0, (0.84 - l) / 0.3)) : d; };
    const [a, b, c] = tones, t = (o: Tone, l: number, most: number) => lit(l, Math.min(most, 0.02 + o.c ** 0.6 * 0.2), warm(o.h, l));
    // De delante atrás: junto a la portada, la luz clara; hacia fuera, los otros tonos.
    const want = [t(a, 0.84, 0.13), t(a, 0.8, 0.17), t(a, 0.66, 0.19), t(b, 0.64, 0.22), t(b, 0.52, 0.2), t(c, 0.56, 0.22), t(c, 0.44, 0.19), t(a, 0.5, 0.2)].flat();
    for (let i = 0; i < want.length; i++) this.inks[i] += (want[i] - this.inks[i]) * k;
  }
  draw(o: Look) {
    const gl = this.gl;
    if (!gl || !this.ok) return;
    const { width: w, height: h } = this.cv, px = w / innerWidth, u = this.at, { box } = o, hot = new Float32Array(LAYERS * 3), cold = new Float32Array(LAYERS * 3);
    for (let i = 0; i < LAYERS; i++) { hot.set(this.inks.subarray(i * 6, i * 6 + 3), i * 3); cold.set(this.inks.subarray(i * 6 + 3, i * 6 + 6), i * 3); }
    gl.viewport(0, 0, w, h);
    // Solo se pinta el trozo de alrededor de la portada.
    const m = o.reach * 1.5 + 4, cut = [box.x - m, innerHeight - box.y - box.h - m, box.w + m * 2, box.h + m * 2].map((v) => Math.round(v * px));
    gl.disable(gl.SCISSOR_TEST);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(cut[0], cut[1], Math.max(0, cut[2]), Math.max(0, cut[3]));
    gl.uniform2f(u.size, w, h);
    gl.uniform4f(u.box, box.x + box.w / 2, box.y + box.h / 2, box.w / 2, box.h / 2);
    gl.uniform1f(u.round_, Math.min(box.r, box.w / 2, box.h / 2));
    gl.uniform1f(u.reach, Math.max(1, o.reach));
    gl.uniform1f(u.time, o.time);
    gl.uniform1f(u.px, px);
    gl.uniform1f(u.glow, o.glow);
    gl.uniform1f(u.gap, o.gap);
    gl.uniform1fv(u.v, o.values);
    gl.uniform3fv(u.hot, hot);
    gl.uniform3fv(u.cold, cold);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
}
