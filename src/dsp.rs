use std::f32::consts::PI;

#[derive(Clone)]
pub struct Audio {
    pub data: Vec<f32>, // amostras intercaladas
    pub ch: usize,
    pub rate: u32,
}

pub fn db(x: f32) -> f32 { 20.0 * x.max(1e-9).log10() }
pub fn lin(d: f32) -> f32 { 10f32.powf(d / 20.0) }
fn coef(ms: f32, rate: u32) -> f32 { (-1.0 / (ms * 0.001 * rate as f32)).exp() }

impl Audio {
    pub fn frames(&self) -> usize { self.data.len() / self.ch }
    pub fn peak(&self) -> f32 { self.data.iter().fold(0.0, |m, s| m.max(s.abs())) }
    pub fn gain(&mut self, g: f32) { self.data.iter_mut().for_each(|s| *s *= g); }

    /// Passa-altas de 12 dB/oitava: remove ronco, vento e batidas no microfone
    pub fn highpass(&mut self, freq: f32) {
        let k = (PI * freq / self.rate as f32).tan();
        let q = 0.7071;
        let a0 = 1.0 + k / q + k * k;
        let b = [1.0 / a0, -2.0 / a0, 1.0 / a0];
        let a = [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
        for c in 0..self.ch {
            biquad(self.data.iter_mut().skip(c).step_by(self.ch), b, a);
        }
    }

    /// Aplica um ganho calculado pelo envelope (ligado entre os canais)
    fn dynamics(&mut self, att: f32, rel: f32, curve: impl Fn(f32) -> f32) {
        let (a, r) = (coef(att, self.rate), coef(rel, self.rate));
        let mut env = 0.0;
        for f in self.data.chunks_mut(self.ch) {
            let x = f.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let k = if x > env { a } else { r };
            env = k * env + (1.0 - k) * x;
            let g = lin(curve(db(env)));
            f.iter_mut().for_each(|s| *s *= g);
        }
    }

    /// Expansor suave: atenua o ruído de fundo nas pausas
    pub fn gate(&mut self, limiar: f32, reducao: f32) {
        self.dynamics(2.0, 150.0, |l| if l < limiar { -((limiar - l) * 2.0).min(reducao) } else { 0.0 });
    }

    pub fn compress(&mut self, limiar: f32, ratio: f32) {
        self.dynamics(8.0, 120.0, |l| if l > limiar { (limiar - l) * (1.0 - 1.0 / ratio) } else { 0.0 });
    }

    /// Reduz sibilância ("s" e "ch") acima de ~5,5 kHz
    pub fn deess(&mut self, limiar: f32) {
        let mut high = self.clone();
        high.highpass(5500.0);
        let low: Vec<f32> = self.data.iter().zip(&high.data).map(|(x, h)| x - h).collect();
        high.compress(limiar, 4.0);
        self.data = low.iter().zip(&high.data).map(|(l, h)| l + h).collect();
    }

    /// Loudness integrado em LUFS (método da ITU-R BS.1770, mono/estéreo)
    pub fn lufs(&self) -> f32 {
        let fs = self.rate as f32;
        let k = (PI * 1681.9745 / fs).tan();
        let q = 0.707175;
        let vh = lin(3.999844);
        let vb = vh.powf(0.499667);
        let a0 = 1.0 + k / q + k * k;
        let b1 = [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0];
        let a1 = [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
        let k = (PI * 38.13547 / fs).tan();
        let q = 0.500327;
        let a0 = 1.0 + k / q + k * k;
        let a2 = [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];

        let mut w = self.data.clone();
        for c in 0..self.ch {
            biquad(w.iter_mut().skip(c).step_by(self.ch), b1, a1);
            biquad(w.iter_mut().skip(c).step_by(self.ch), [1.0, -2.0, 1.0], a2);
        }
        let block = (self.rate as usize * 2 / 5).min(self.frames()).max(1);
        let step = (self.rate as usize / 10).max(1);
        let z: Vec<f32> = (0..=self.frames().saturating_sub(block))
            .step_by(step)
            .map(|i| {
                let s = w.iter().skip(i * self.ch).take(block * self.ch);
                s.map(|x| x * x).sum::<f32>() / block as f32
            })
            .collect();
        let loud = |p: f32| -0.691 + 10.0 * p.max(1e-12).log10();
        let mean = |gate: f32| {
            let v: Vec<f32> = z.iter().copied().filter(|&p| loud(p) > gate).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        loud(mean((loud(mean(-70.0)) - 10.0).max(-70.0)))
    }

    /// Limitador com antecipação (pico de amostra)
    pub fn limit(&mut self, teto_db: f32) {
        let teto = lin(teto_db);
        let mut g: Vec<f32> = self.data.chunks(self.ch)
            .map(|f| (teto / f.iter().fold(1e-9f32, |m, s| m.max(s.abs()))).min(1.0))
            .collect();
        let att = coef(2.0, self.rate);
        let rel = coef(80.0, self.rate);
        for i in (0..g.len().saturating_sub(1)).rev() {
            g[i] = g[i].min(1.0 - (1.0 - g[i + 1]) * att);
        }
        for i in 1..g.len() {
            g[i] = g[i].min(1.0 - (1.0 - g[i - 1]) * rel);
        }
        for (f, g) in self.data.chunks_mut(self.ch).zip(g) {
            f.iter_mut().for_each(|s| *s *= g);
        }
    }

    pub fn normalize(&mut self, alvo: f32, teto: f32) {
        let atual = self.lufs();
        if atual > -70.0 {
            self.gain(lin(alvo - atual));
            self.limit(teto);
        }
    }

    pub fn fade(&mut self, a: usize, b: usize, entrada: bool) {
        let n = (b - a).max(1) as f32;
        for (i, f) in self.data[a * self.ch..b * self.ch].chunks_mut(self.ch).enumerate() {
            let t = i as f32 / n;
            let g = if entrada { t } else { 1.0 - t };
            f.iter_mut().for_each(|s| *s *= g);
        }
    }

    pub fn load(path: &std::path::Path) -> Result<Self, hound::Error> {
        let mut r = hound::WavReader::open(path)?;
        let s = r.spec();
        let data = match s.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<Vec<_>, _>>()?,
            hound::SampleFormat::Int => {
                let m = (1i64 << (s.bits_per_sample - 1)) as f32;
                r.samples::<i32>().map(|x| x.map(|v| v as f32 / m)).collect::<Result<Vec<_>, _>>()?
            }
        };
        Ok(Audio { data, ch: s.channels as usize, rate: s.sample_rate })
    }

    /// Exporta WAV de 24 bits
    pub fn save(&self, path: &std::path::Path) -> Result<(), hound::Error> {
        let spec = hound::WavSpec {
            channels: self.ch as u16,
            sample_rate: self.rate,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec)?;
        for s in &self.data {
            w.write_sample((s.clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
        }
        w.finalize()
    }
}

fn biquad<'a>(it: impl Iterator<Item = &'a mut f32>, b: [f32; 3], a: [f32; 2]) {
    // f64 mantém o filtro estável em frequências baixas
    let (mut z1, mut z2) = (0.0f64, 0.0f64);
    for s in it {
        let x = *s as f64;
        let y = b[0] as f64 * x + z1;
        z1 = b[1] as f64 * x - a[0] as f64 * y + z2;
        z2 = b[2] as f64 * x - a[1] as f64 * y;
        *s = y as f32;
    }
}

#[derive(Clone, Copy)]
pub enum Band { Peak, LowShelf, HighShelf, LowPass }

/// FFT radix-2 no próprio vetor (tamanho potência de 2)
fn fft(v: &mut [(f32, f32)], sign: f32) {
    let n = v.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { v.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        for k in 0..len / 2 {
            let (s, c) = (sign * 2.0 * PI * k as f32 / len as f32).sin_cos();
            for i in (k..n).step_by(len) {
                let (a, b) = (v[i], v[i + len / 2]);
                let t = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                v[i] = (a.0 + t.0, a.1 + t.1);
                v[i + len / 2] = (a.0 - t.0, a.1 - t.1);
            }
        }
        len *= 2;
    }
}

impl Audio {
    /// Equalizador (fórmulas do "Audio EQ Cookbook")
    pub fn eq(&mut self, tipo: Band, freq: f32, ganho: f32, q: f32) {
        let w = 2.0 * PI * freq.min(self.rate as f32 * 0.45) / self.rate as f32;
        let (s, c) = w.sin_cos();
        let (al, g) = (s / (2.0 * q), 10f32.powf(ganho / 40.0));
        let r = 2.0 * g.sqrt() * al;
        let (p, m) = (g + 1.0, g - 1.0);
        let (b, a) = match tipo {
            Band::Peak => ([1.0 + al * g, -2.0 * c, 1.0 - al * g], [1.0 + al / g, -2.0 * c, 1.0 - al / g]),
            Band::LowShelf => ([g * (p - m * c + r), 2.0 * g * (m - p * c), g * (p - m * c - r)],
                [p + m * c + r, -2.0 * (m + p * c), p + m * c - r]),
            Band::HighShelf => ([g * (p + m * c + r), -2.0 * g * (m + p * c), g * (p + m * c - r)],
                [p - m * c + r, 2.0 * (m - p * c), p - m * c - r]),
            Band::LowPass => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        };
        for ch in 0..self.ch {
            biquad(self.data.iter_mut().skip(ch).step_by(self.ch),
                [b[0] / a[0], b[1] / a[0], b[2] / a[0]], [a[1] / a[0], a[2] / a[0]]);
        }
    }

    /// Redução de ruído espectral: estima o ruído nos momentos mais baixos
    pub fn denoise(&mut self, forca: f32, piso_db: f32) {
        const N: usize = 2048;
        const H: usize = N / 4;
        let win: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()).collect();
        for ch in 0..self.ch {
            let mut x = vec![0.0; N];
            x.extend(self.data.iter().skip(ch).step_by(self.ch));
            x.resize(x.len() + N, 0.0);
            let spectrum = |i: usize| {
                let mut v: Vec<(f32, f32)> = (0..N).map(|k| (x[i + k] * win[k], 0.0)).collect();
                fft(&mut v, -1.0);
                v
            };
            let starts: Vec<usize> = (0..=x.len() - N).step_by(H).collect();
            let mags: Vec<Vec<f32>> = starts.iter()
                .map(|&i| spectrum(i)[..=N / 2].iter().map(|c| c.0.hypot(c.1)).collect())
                .collect();
            // ignora silêncio digital, como os espaços entre clipes
            let real: Vec<&Vec<f32>> = mags.iter().filter(|m| m.iter().sum::<f32>() > 0.05).collect();
            if real.is_empty() { continue; }
            let noise: Vec<f32> = (0..=N / 2).map(|b| {
                let mut col: Vec<f32> = real.iter().map(|m| m[b]).collect();
                col.sort_by(f32::total_cmp);
                col[col.len() / 10] * 1.8
            }).collect();
            let floor = lin(piso_db);
            let mut prev = vec![1.0f32; N / 2 + 1];
            let mut out = vec![0.0; x.len()];
            for (&i, mag) in starts.iter().zip(&mags) {
                let mut v = spectrum(i);
                for b in 0..=N / 2 {
                    let g = (1.0 - forca * noise[b] / mag[b].max(1e-9)).max(floor);
                    prev[b] = g.max(prev[b] * 0.7); // suaviza e evita "bolhas"
                    v[b] = (v[b].0 * prev[b], v[b].1 * prev[b]);
                    if b > 0 && b < N / 2 { v[N - b] = (v[b].0, -v[b].1); }
                }
                fft(&mut v, 1.0);
                for k in 0..N { out[i + k] += v[k].0 * win[k] / (N as f32 * 1.5); }
            }
            for (f, s) in self.data.chunks_mut(self.ch).zip(&out[N..]) { f[ch] = *s; }
        }
    }

    /// Aplica o efeito num nível de referência, para os limiares valerem em qualquer gravação
    pub fn leveled(&mut self, f: impl FnOnce(&mut Audio)) {
        let l = self.lufs();
        let g = if l > -70.0 { lin(-20.0 - l) } else { 1.0 };
        self.gain(g);
        f(self);
        self.gain(1.0 / g);
        self.limit(-1.0);
    }

    pub fn clear_voice(&mut self) {
        self.eq(Band::Peak, 300.0, -2.5, 1.0);
        self.eq(Band::Peak, 4000.0, 3.0, 0.9);
        self.eq(Band::HighShelf, 10000.0, 2.0, 0.7);
    }

    pub fn warm_voice(&mut self) {
        self.eq(Band::LowShelf, 160.0, 3.0, 0.7);
        self.eq(Band::Peak, 3000.0, -1.5, 1.0);
    }

    pub fn telephone(&mut self) {
        for _ in 0..2 {
            self.highpass(350.0);
            self.eq(Band::LowPass, 3400.0, 0.0, 0.707);
        }
    }

    /// Reverberação curta de sala (filtros comb e passa-tudo)
    pub fn room(&mut self, mix: f32) {
        for ch in 0..self.ch {
            let dry: Vec<f32> = self.data.iter().skip(ch).step_by(self.ch).copied().collect();
            let size = |ms: f32| ((ms * 0.001 * self.rate as f32) as usize).max(1);
            let mut wet = vec![0.0; dry.len()];
            for ms in [29.7, 37.1, 41.1, 43.7] {
                let mut d = vec![0.0; size(ms)];
                let len = d.len();
                for (i, (w, x)) in wet.iter_mut().zip(&dry).enumerate() {
                    let y = d[i % len];
                    d[i % len] = x + y * 0.75;
                    *w += y * 0.25;
                }
            }
            for ms in [5.0, 1.7] {
                let mut d = vec![0.0; size(ms)];
                let len = d.len();
                for (i, w) in wet.iter_mut().enumerate() {
                    let y = d[i % len];
                    let x = *w;
                    d[i % len] = x + y * 0.7;
                    *w = y - 0.7 * d[i % len];
                }
            }
            for (f, w) in self.data.chunks_mut(self.ch).zip(wet) { f[ch] += w * mix; }
        }
    }

    /// Cadeia completa: limpeza, equalização, dinâmica e loudness final
    pub fn preset(&mut self, alvo: f32, ruido: f32, ratio: f32, voz: fn(&mut Audio)) {
        self.highpass(75.0);
        self.denoise(ruido, -18.0);
        voz(self);
        self.leveled(|a| {
            a.deess(-28.0);
            a.compress(-24.0, ratio);
        });
        self.normalize(alvo, -1.0);
    }
}
