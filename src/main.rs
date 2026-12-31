mod dsp;
mod ui;
mod welcome;
mod fx;
mod project;
mod keys;
mod view;
use welcome::tr;
mod clips;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dsp::{db, lin, Audio};
use rodio::{buffer::SamplesBuffer, OutputStream, OutputStreamHandle, Sink};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone)]
struct Track { name: String, audio: Audio, vol: f32, mute: bool, solo: bool, pan: f32, clips: clips::Clips }

struct Rec { _stream: cpal::Stream, buf: Arc<Mutex<Vec<f32>>>, rate: u32, ch: usize, at: usize, peaks: Vec<f32>, done: usize }

#[derive(Default)]
struct Master { peaks: Vec<f32>, lufs: f32, peak: f32, key: Vec<(f32, f32, bool, bool)>, valid: bool }

#[derive(Default)]
struct App {
    track_selected: bool,
    track_clip: Option<Track>,
    home: welcome::Home,
    dock_flip: bool,
    hide_tools: bool,
    hide_master: bool,
    mixer_float: bool,
    my_layout: Vec<f32>,
    help: bool,
    rack_flip: bool,
    mixer_flip: bool,
    snap_on: bool,
    grid: f32,
    tolerance: f32,
    project: Option<std::path::PathBuf>,
    last_save: Option<Instant>,
    window: (f32, f32),
    track_drag: Option<usize>,
    fx_open: Option<usize>,
    fx_values: Vec<Vec<f32>>,
    welcome: bool,
    recent: Vec<std::path::PathBuf>,
    outs: Vec<String>,
    output: Option<String>, // None = saída padrão
    menu_at: (usize, usize), // faixa e quadro do clique direito
    light: bool,
    drag: Option<(usize, usize, usize)>, // faixa, clipe, ponto agarrado
    master: Master,
    master_db: f32,
    tracks: Vec<Track>,
    undo: Vec<Vec<Track>>,
    active: usize,
    rate: u32,
    sel: (usize, usize), // sel.0 também é o cursor
    anchor: usize,
    view: usize,
    zoom: f32,
    clip: Option<Audio>,
    out: Option<(OutputStream, OutputStreamHandle)>,
    play: Option<(Sink, Instant, usize)>,
    rec: Option<Rec>,
    status: String,
    paused: Option<Instant>,
    out_vol: f32,
    mic_gain: f32,
    mics: Vec<String>,
    mic: Option<String>, // None = microfone padrão
}

/// Converte taxa de amostragem (interpolação linear) e número de canais
fn convert(a: &Audio, rate: u32, ch: usize) -> Audio {
    let step = a.rate as f64 / rate as f64;
    let n = (a.frames() as f64 / step) as usize;
    let mut data = Vec::with_capacity(n * ch);
    for i in 0..n {
        let p = i as f64 * step;
        let (j, t) = (p as usize, p.fract() as f32);
        let k = (j + 1).min(a.frames() - 1);
        for c in 0..ch {
            let c = c.min(a.ch - 1);
            data.push(a.data[j * a.ch + c] * (1.0 - t) + a.data[k * a.ch + c] * t);
        }
    }
    Audio { data, ch, rate }
}

fn input<T: cpal::SizedSample>(d: &cpal::Device, c: &cpal::StreamConfig, buf: Arc<Mutex<Vec<f32>>>)
    -> Result<cpal::Stream, cpal::BuildStreamError> where f32: cpal::FromSample<T> {
    d.build_input_stream(c, move |x: &[T], _: &cpal::InputCallbackInfo| {
        if let Ok(mut b) = buf.lock() {
            b.extend(x.iter().map(|s| <f32 as cpal::FromSample<T>>::from_sample_(*s)));
        }
    }, |e| eprintln!("{e}"), None)
}

fn open_mic(at: usize, name: Option<&str>) -> Result<Rec, String> {
    let host = cpal::default_host();
    let d = match name {
        Some(n) => host.input_devices().map_err(|e| e.to_string())?
            .find(|d| d.name().is_ok_and(|x| x == n)),
        None => host.default_input_device(),
    }.ok_or("microfone não encontrado")?;
    let cfg = d.default_input_config().map_err(|e| e.to_string())?;
    let buf = Arc::new(Mutex::new(Vec::new()));
    let c = cfg.config();
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => input::<f32>(&d, &c, buf.clone()),
        cpal::SampleFormat::I16 => input::<i16>(&d, &c, buf.clone()),
        cpal::SampleFormat::I32 => input::<i32>(&d, &c, buf.clone()),
        cpal::SampleFormat::U16 => input::<u16>(&d, &c, buf.clone()),
        f => return Err(format!("formato não suportado: {f}")),
    }.map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Rec { _stream: stream, buf, rate: c.sample_rate.0, ch: c.channels as usize, at, peaks: Vec::new(), done: 0 })
}

impl App {
    fn snapshot(&mut self) {
        self.master.valid = false;
        self.undo.push(self.tracks.clone());
        if self.undo.len() > 10 { self.undo.remove(0); }
    }

    fn add(&mut self, name: String, a: Audio) {
        if self.tracks.is_empty() { self.rate = a.rate; }
        let audio = convert(&a, self.rate, a.ch);
        let clips = vec![(0, audio.frames())];
        self.tracks.push(Track { name, audio, vol: 0.0, mute: false, solo: false, pan: 0.0, clips });
        self.active = self.tracks.len() - 1;
    }

    /// Trecho selecionado dentro da faixa ativa (ou a faixa inteira)
    fn range(&self) -> Option<(usize, usize)> {
        let n = self.tracks.get(self.active)?.audio.frames();
        let (a, b) = if self.sel.1 > self.sel.0 { (self.sel.0.min(n), self.sel.1.min(n)) } else { (0, n) };
        (b > a).then_some((a, b))
    }

    fn effect(&mut self, f: impl FnOnce(&mut Audio)) {
        let Some((a, b)) = self.range() else { return };
        self.stop();
        self.snapshot();
        let au = &mut self.tracks[self.active].audio;
        let mut part = Audio { data: au.data[a * au.ch..b * au.ch].to_vec(), ..*au };
        f(&mut part);
        self.status = format!("{}: {:.1} LUFS, {} {:.1} dBFS", tr("Trecho"), part.lufs(), tr("pico"), db(part.peak()));
        au.data.splice(a * au.ch..b * au.ch, part.data);
    }

    fn copy(&mut self, cut: bool) {
        if self.sel.1 <= self.sel.0 { return; }
        let Some((a, b)) = self.range() else { return };
        let au = &self.tracks[self.active].audio;
        self.clip = Some(Audio { data: au.data[a * au.ch..b * au.ch].to_vec(), ch: au.ch, rate: au.rate });
        if cut { self.delete(); }
    }

    fn delete(&mut self) {
        if self.sel.1 <= self.sel.0 { return; }
        let Some((a, b)) = self.range() else { return };
        self.stop();
        self.snapshot();
        let au = &mut self.tracks[self.active].audio;
        au.data.drain(a * au.ch..b * au.ch);
        clips::ripple_remove(&mut self.tracks[self.active].clips, a, b);
        self.sel = (a, a);
    }

    fn paste(&mut self) {
        let Some(c) = self.clip.clone() else { return };
        if self.tracks.is_empty() { return; }
        self.stop();
        self.snapshot();
        let au = &mut self.tracks[self.active].audio;
        let c = convert(&c, au.rate, au.ch);
        let at = self.sel.0 * au.ch;
        if at > au.data.len() { au.data.resize(at, 0.0); }
        let end = (self.sel.1 * au.ch).clamp(at, au.data.len());
        let (from, to, n) = (self.sel.0, end / au.ch, c.frames());
        au.data.splice(at..end, c.data);
        let list = &mut self.tracks[self.active].clips;
        clips::ripple_remove(list, from, to);
        clips::ripple_insert(list, from, n);
    }

    fn mix(&self) -> Audio {
        let solo = self.tracks.iter().any(|t| t.solo);
        let mut data = Vec::<f32>::new();
        for t in self.tracks.iter().filter(|t| !t.mute && (!solo || t.solo)) {
            let n = t.audio.frames() * 2;
            if n > data.len() { data.resize(n, 0.0); }
            let g = lin(t.vol);
            for (i, f) in t.audio.data.chunks(t.audio.ch).enumerate() {
                data[2 * i] += f[0] * g * (1.0 - t.pan).min(1.0);
                data[2 * i + 1] += f[t.audio.ch - 1] * g * (1.0 + t.pan).min(1.0);
            }
        }
        Audio { data, ch: 2, rate: self.rate.max(1) }
    }

    fn start(&mut self) {
        self.stop_play();
        self.open_output();
        let Some((_, h)) = &self.out else { return };
        let m = self.mix();
        let from = self.sel.0.min(m.frames());
        let to = if self.sel.1 > self.sel.0 && self.rec.is_none() { self.sel.1.min(m.frames()) } else { m.frames() };
        if let Ok(sink) = Sink::try_new(h) {
            sink.append(SamplesBuffer::new(2, m.rate, m.data[from * 2..to.max(from) * 2].to_vec()));
            self.play = Some((sink, Instant::now(), from));
        }
    }

    fn stop_play(&mut self) {
        if let Some((s, ..)) = self.play.take() { s.stop(); }
        self.paused = None;
    }

    /// Para a reprodução e, se houver gravação, cria a nova faixa
    fn stop(&mut self) {
        self.stop_play();
        let Some(Rec { _stream, buf, rate, ch, at, .. }) = self.rec.take() else { return };
        drop(_stream);
        let raw = buf.lock().map(|b| b.clone()).unwrap_or_default();
        if raw.len() < ch { return; }
        let gain = self.mic_gain;
        let mono = raw.chunks_exact(ch).map(|f| (f.iter().sum::<f32>() / ch as f32 * gain).clamp(-1.0, 1.0)).collect();
        let project = if self.tracks.is_empty() { rate } else { self.rate };
        let a = Audio { data: mono, ch: 1, rate };
        if self.tracks.is_empty() {
            self.rate = project;
            self.new_track();
        }
        self.snapshot();
        let t = &mut self.tracks[self.active];
        let a = convert(&a, t.audio.rate, t.audio.ch);
        let pos = clips::free_pos(&t.clips, a.frames(), at, None);
        t.put(pos, &a.data);
        self.sel = (pos + a.frames(), pos + a.frames());
        if pos != at { self.status = tr("Não coube no cursor: o clipe foi para o espaço livre mais próximo").into(); }
    }

    fn record(&mut self) {
        self.stop();
        // se o cursor está dentro de um clipe, grava logo depois dele
        let at = self.sel.0;
        let inside = self.tracks.get(self.active)
            .and_then(|t| t.clips.iter().find(|c| at >= c.0 && at < c.1));
        let at = inside.map_or(at, |c| c.1);
        self.sel = (at, at);
        match open_mic(self.sel.0, self.mic.as_deref()) {
            Ok(r) => {
                if self.tracks.is_empty() { self.rate = r.rate; }
                self.rec = Some(r);
                self.start(); // toca as outras faixas como guia
                self.status = tr("Gravando... use fones para evitar retorno").into();
            }
            Err(e) => self.status = format!("{}: {e}", tr("Erro na gravação")),
        }
    }

    fn import(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_file() else { return };
        self.import_path(p);
    }

    fn import_path(&mut self, p: std::path::PathBuf) {
        if p.extension().is_some_and(|e| e == "s4ud") { return self.open_project(&p); }
        self.stop();
        match Audio::load(&p) {
            Ok(a) if (1..=2).contains(&a.ch) && a.frames() > 0 => {
                self.snapshot();
                self.add(p.file_stem().unwrap_or_default().to_string_lossy().into(), a);
                self.remember(&p);
            }
            Ok(_) => self.status = tr("Use um WAV mono ou estéreo com áudio").into(),
            Err(e) => self.status = format!("{}: {e}", tr("Erro ao abrir")),
        }
    }

    fn export(&mut self) {
        self.stop();
        let mut m = self.mix();
        m.gain(lin(self.master_db));
        if m.data.is_empty() { return; }
        let d = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_file_name("mixagem.wav");
        let Some(p) = d.save_file() else { return };
        self.status = match m.save(&p) {
            Ok(()) => format!("{}: {:.1} LUFS, {} {:.1} dBFS", tr("Exportado"), m.lufs(), tr("pico"), db(m.peak())),
            Err(e) => format!("{}: {e}", tr("Erro ao exportar")),
        };
        if p.exists() { self.remember(&p); }
    }

}

fn main() -> eframe::Result<()> {
    let mics = cpal::default_host().input_devices()
        .map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
    let mut app = App { window: (1200.0, 800.0), zoom: 1.0, out_vol: 1.0, mic_gain: 1.0, mics, ..Default::default() };
    app.load_config();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([app.window.0, app.window.1])
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native("Silver4UD1O", options, Box::new(|cc| {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        ui::theme(&cc.egui_ctx, app.light);
        Box::new(app)
    }))
}
