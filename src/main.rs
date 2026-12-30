mod dsp;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dsp::{db, lin, Audio};
use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke};
use rodio::{buffer::SamplesBuffer, OutputStream, OutputStreamHandle, Sink};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone)]
struct Track { name: String, audio: Audio, vol: f32, mute: bool, solo: bool }

struct Rec { _stream: cpal::Stream, buf: Arc<Mutex<Vec<f32>>>, rate: u32, ch: usize, at: usize }

#[derive(Default)]
struct App {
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

fn open_mic(at: usize) -> Result<Rec, String> {
    let d = cpal::default_host().default_input_device().ok_or("nenhum microfone")?;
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
    Ok(Rec { _stream: stream, buf, rate: c.sample_rate.0, ch: c.channels as usize, at })
}

impl App {
    fn snapshot(&mut self) {
        self.undo.push(self.tracks.clone());
        if self.undo.len() > 10 { self.undo.remove(0); }
    }

    fn add(&mut self, name: String, a: Audio) {
        if self.tracks.is_empty() { self.rate = a.rate; }
        let audio = convert(&a, self.rate, a.ch);
        self.tracks.push(Track { name, audio, vol: 0.0, mute: false, solo: false });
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
        self.status = format!("Trecho: {:.1} LUFS, pico {:.1} dBFS", part.lufs(), db(part.peak()));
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
        au.data.splice(at..end, c.data);
    }

    fn mix(&self) -> Audio {
        let solo = self.tracks.iter().any(|t| t.solo);
        let mut data = Vec::<f32>::new();
        for t in self.tracks.iter().filter(|t| !t.mute && (!solo || t.solo)) {
            let n = t.audio.frames() * 2;
            if n > data.len() { data.resize(n, 0.0); }
            let g = lin(t.vol);
            for (i, f) in t.audio.data.chunks(t.audio.ch).enumerate() {
                data[2 * i] += f[0] * g;
                data[2 * i + 1] += f[t.audio.ch - 1] * g;
            }
        }
        Audio { data, ch: 2, rate: self.rate.max(1) }
    }

    fn start(&mut self) {
        self.stop_play();
        if self.out.is_none() { self.out = OutputStream::try_default().ok(); }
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
    }

    /// Para a reprodução e, se houver gravação, cria a nova faixa
    fn stop(&mut self) {
        self.stop_play();
        let Some(Rec { _stream, buf, rate, ch, at }) = self.rec.take() else { return };
        drop(_stream);
        let raw = buf.lock().map(|b| b.clone()).unwrap_or_default();
        if raw.len() < ch { return; }
        let mono = raw.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
        let project = if self.tracks.is_empty() { rate } else { self.rate };
        let mut a = convert(&Audio { data: mono, ch: 1, rate }, project, 1);
        a.data.splice(0..0, std::iter::repeat(0.0).take(at));
        self.snapshot();
        self.add(format!("Gravação {}", self.tracks.len() + 1), a);
    }

    fn record(&mut self) {
        self.stop();
        match open_mic(self.sel.0) {
            Ok(r) => {
                self.rec = Some(r);
                self.start(); // toca as outras faixas como guia
                self.status = "Gravando... use fones para evitar retorno".into();
            }
            Err(e) => self.status = format!("Erro na gravação: {e}"),
        }
    }

    fn import(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_file() else { return };
        self.stop();
        match Audio::load(&p) {
            Ok(a) if (1..=2).contains(&a.ch) && a.frames() > 0 => {
                self.snapshot();
                self.add(p.file_stem().unwrap_or_default().to_string_lossy().into(), a);
            }
            Ok(_) => self.status = "Use um WAV mono ou estéreo com áudio".into(),
            Err(e) => self.status = format!("Erro ao abrir: {e}"),
        }
    }

    fn export(&mut self) {
        self.stop();
        let m = self.mix();
        if m.data.is_empty() { return; }
        let d = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_file_name("mixagem.wav");
        let Some(p) = d.save_file() else { return };
        self.status = match m.save(&p) {
            Ok(()) => format!("Exportado: {:.1} LUFS, pico {:.1} dBFS", m.lufs(), db(m.peak())),
            Err(e) => format!("Erro ao exportar: {e}"),
        };
    }

    fn tracks_ui(&mut self, ui: &mut egui::Ui) {
        if self.tracks.is_empty() {
            ui.label("Clique em ● Gravar ou Importar para começar.");
            return;
        }
        let longest = self.tracks.iter().map(|t| t.audio.frames()).max().unwrap_or(1).max(1);
        let span = ((longest as f32 / self.zoom) as usize).max(100);
        let max_view = longest.saturating_sub(span);
        self.view = self.view.min(max_view);
        ui.add(egui::Slider::new(&mut self.view, 0..=max_view).show_value(false).text("rolar"));
        let secs = |f: usize| f as f32 / self.rate as f32;
        ui.label(format!("Cursor {:.2}s | seleção {:.2}s", secs(self.sel.0), secs(self.sel.1 - self.sel.0)));
        let (view, playing) = (self.view, self.play.as_ref().filter(|p| !p.0.empty())
            .map(|p| p.2 + (p.1.elapsed().as_secs_f32() * self.rate as f32) as usize));
        for i in 0..self.tracks.len() {
            let t = &mut self.tracks[i];
            ui.horizontal(|ui| {
                if ui.selectable_label(self.active == i, t.name.as_str()).clicked() { self.active = i; }
                ui.toggle_value(&mut t.mute, "Mudo");
                ui.toggle_value(&mut t.solo, "Solo");
                ui.add(egui::Slider::new(&mut t.vol, -30.0..=12.0).suffix(" dB"));
            });
            let (resp, p) = ui.allocate_painter(vec2(ui.available_width(), 110.0), Sense::click_and_drag());
            let r = resp.rect;
            let frame = |x: f32| view + (((x - r.left()) / r.width()).clamp(0.0, 1.0) * span as f32) as usize;
            let to_x = |f: usize| r.left() + (f as f32 - view as f32) / span as f32 * r.width();
            if let Some(m) = resp.interact_pointer_pos() {
                self.active = i;
                if resp.drag_started() {
                    self.anchor = frame(ui.input(|i| i.pointer.press_origin()).unwrap_or(m).x);
                }
                if resp.dragged() {
                    let f = frame(m.x);
                    self.sel = (self.anchor.min(f), self.anchor.max(f));
                }
                if resp.clicked() { self.sel = (frame(m.x), frame(m.x)); }
            }
            let p = p.with_clip_rect(r);
            p.rect_filled(r, 4.0, Color32::from_rgb(20, 24, 32));
            if self.active == i {
                let s = Rect::from_min_max(pos2(to_x(self.sel.0), r.top()), pos2(to_x(self.sel.1), r.bottom()));
                p.rect_filled(s, 0.0, Color32::from_rgb(55, 75, 115));
            }
            let au = &self.tracks[i].audio;
            let cols = r.width() as usize;
            for x in 0..cols {
                let a = (view + x * span / cols).min(au.frames());
                let b = (view + (x + 1) * span / cols).min(au.frames());
                if a >= au.frames() { break; }
                let h = au.data[a * au.ch..b * au.ch].iter().fold(0.0f32, |m, s| m.max(s.abs())).min(1.0) * 52.0;
                let px = r.left() + x as f32;
                p.line_segment([pos2(px, r.center().y - h), pos2(px, r.center().y + h)],
                    Stroke::new(1.0, Color32::from_rgb(190, 200, 215)));
            }
            p.vline(to_x(self.sel.0), r.y_range(), Stroke::new(1.0, Color32::WHITE));
            if let Some(pos) = playing {
                p.vline(to_x(pos), r.y_range(), Stroke::new(2.0, Color32::YELLOW));
            }
        }
    }
}

fn preset(a: &mut Audio, alvo: f32, gate: bool) {
    a.highpass(80.0);
    if gate { a.gate(-45.0, 12.0); }
    a.deess(-28.0);
    a.compress(-20.0, 3.0);
    a.normalize(alvo, -1.0);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.play.is_some() || self.rec.is_some() { ctx.request_repaint(); }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if self.rec.is_some() || self.play.as_ref().is_some_and(|p| !p.0.empty()) { self.stop(); } else { self.start(); }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) { self.delete(); }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.heading("Silver4UD1O");
            ui.horizontal_wrapped(|ui| {
                if ui.button("● Gravar").clicked() { self.record(); }
                if ui.button("▶ Tocar").clicked() { self.stop(); self.start(); }
                if ui.button("■ Parar").clicked() { self.stop(); }
                ui.separator();
                if ui.button("Importar WAV").clicked() { self.import(); }
                if ui.button("Exportar mixagem").clicked() { self.export(); }
                ui.separator();
                if ui.button("Zoom +").clicked() { self.zoom = (self.zoom * 2.0).min(512.0); self.view = self.sel.0; }
                if ui.button("Zoom -").clicked() { self.zoom = (self.zoom / 2.0).max(1.0); }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Desfazer").clicked() {
                    self.stop();
                    if let Some(t) = self.undo.pop() {
                        self.tracks = t;
                        self.active = self.active.min(self.tracks.len().saturating_sub(1));
                    }
                }
                if ui.button("Recortar").clicked() { self.copy(true); }
                if ui.button("Copiar").clicked() { self.copy(false); }
                if ui.button("Colar").clicked() { self.paste(); }
                if ui.button("Apagar").clicked() { self.delete(); }
                if ui.button("Remover faixa").clicked() && self.active < self.tracks.len() {
                    self.stop();
                    self.snapshot();
                    self.tracks.remove(self.active);
                    self.active = 0;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Efeitos:");
                if ui.button("Silenciar").clicked() { self.effect(|a| a.data.fill(0.0)); }
                if ui.button("Fade in").clicked() { self.effect(|a| a.fade(0, a.frames(), true)); }
                if ui.button("Fade out").clicked() { self.effect(|a| a.fade(0, a.frames(), false)); }
                if ui.button("Remover ronco").clicked() { self.effect(|a| a.highpass(80.0)); }
                if ui.button("Redutor de ruído").clicked() { self.effect(|a| a.gate(-45.0, 12.0)); }
                if ui.button("De-esser").clicked() { self.effect(|a| a.deess(-28.0)); }
                if ui.button("Compressor").clicked() { self.effect(|a| a.compress(-20.0, 3.0)); }
                if ui.button("★ YouTube").clicked() { self.effect(|a| preset(a, -14.0, true)); }
                if ui.button("★ Dublagem").clicked() { self.effect(|a| preset(a, -23.0, false)); }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| ui.label(&self.status));
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().drag_to_scroll(false).show(ui, |ui| self.tracks_ui(ui));
        });
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native("Silver4UD1O", Default::default(),
        Box::new(|_| Box::new(App { zoom: 1.0, ..Default::default() })))
}
