//! ¿Son la misma grabación? Compara un fragmento con una canción entera por su huella acústica
//! (Haitsma-Kalker, 2002). Entrada: dos archivos de muestras f32 mono a 5512 Hz.
//! Escribe la proporción de bits distintos en el mejor encaje (azar ≈ 0,5; misma grabación < 0,35) y el segundo.

const N: usize = 2048;
const HOP: usize = 64;
const SR: f64 = 5512.0;

fn read(p: &str) -> Vec<f32> {
    std::fs::read(p).expect(p).as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -std::f64::consts::TAU / len as f64;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wi, wr) = (a * k as f64).sin_cos();
                let (x, y) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[y] * wr - im[y] * wi, re[y] * wi + im[y] * wr);
                re[y] = re[x] - tr;
                im[y] = im[x] - ti;
                re[x] += tr;
                im[x] += ti;
            }
        }
        len <<= 1;
    }
}

fn print(x: &[f32]) -> Vec<u32> {
    let edge = |i: usize| 300.0 * (2000f64 / 300.0).powf(i as f64 / 33.0);
    let bins: Vec<(usize, usize)> =
        (0..33).map(|i| ((edge(i) * N as f64 / SR).ceil() as usize, (edge(i + 1) * N as f64 / SR).ceil() as usize)).collect();
    let mut prev: Option<[f64; 32]> = None;
    let mut out = Vec::new();
    for f in x.windows(N).step_by(HOP) {
        let mut re: Vec<f64> = f
            .iter()
            .enumerate()
            .map(|(i, v)| *v as f64 * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos()))
            .collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        let e: Vec<f64> = bins.iter().map(|&(a, b)| (a..b).map(|k| re[k] * re[k] + im[k] * im[k]).sum()).collect();
        let d: [f64; 32] = std::array::from_fn(|i| e[i] - e[i + 1]);
        if let Some(p) = prev {
            out.push((0..32).fold(0u32, |a, i| a << 1 | (d[i] - p[i] > 0.0) as u32));
        }
        prev = Some(d);
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (clip, full) = (print(&read(&a[1])), print(&read(&a[2])));
    let best = full
        .windows(clip.len())
        .enumerate()
        .map(|(i, w)| (w.iter().zip(&clip).map(|(x, y)| (x ^ y).count_ones()).sum::<u32>(), i))
        .min()
        .unwrap_or((u32::MAX, 0));
    println!("{:.3} {:.1}", best.0 as f64 / (clip.len() as f64 * 32.0), best.1 as f64 * HOP as f64 / SR);
}
