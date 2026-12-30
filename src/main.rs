mod dsp;
use dsp::{db, lin, Audio};
use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke};
use rodio::{buffer::SamplesBuffer, OutputStream, OutputStreamHandle, Sink};
use std::time::Instant;

#[derive(Default)]
struct App {
    audio: Option<Audio>,
    undo: Vec<Audio>,
    sel: (usize, usize), // em quadros
    anchor: usize,
    out: Option<(OutputStream, OutputStreamHandle)>,
    play: Option<(Sink, Instant, usize)>,
    status: String,
}

impl App {
    /// Seleção, ou o arquivo inteiro se não houver seleção
    fn range(&self) -> (usize, usize) {
        let n = self.audio.as_ref().map_or(0, |a| a.frames());
        if self.sel.1 > self.sel.0 { (self.sel.0.min(n), self.sel.1.min(n)) } else { (0, n) }
    }

    fn stop(&mut self) {
        if let Some((s, ..)) = self.play.take() { s.stop(); }
    }

    fn edit(&mut self, f: impl FnOnce(&mut Audio, usize, usize)) {
        self.stop();
        let (a, b) = self.range();
        if let Some(au) = self.audio.as_mut() {
            self.undo.push(au.clone());
            if self.undo.len() > 10 { self.undo.remove(0); }
            f(au, a, b);
            self.status = format!("Pronto: {:.1} LUFS, pico {:.1} dBFS", au.lufs(), db(au.peak()));
        }
    }

    fn start(&mut self) {
        self.stop();
        if self.out.is_none() { self.out = OutputStream::try_default().ok(); }
        let (a, b) = self.range();
        let (Some(au), Some((_, h))) = (&self.audio, &self.out) else {
            self.status = "Sem áudio ou sem dispositivo de saída".into();
            return;
        };
        if let Ok(sink) = Sink::try_new(h) {
            let part = au.data[a * au.ch..b * au.ch].to_vec();
            sink.append(SamplesBuffer::new(au.ch as u16, au.rate, part));
            self.play = Some((sink, Instant::now(), a));
        }
    }

    fn open(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_file() else { return };
        self.stop();
        match Audio::load(&p) {
            Ok(a) if a.ch > 0 && a.ch <= 2 && a.frames() > 0 => {
                self.status = format!("{} Hz, {} canal(is), {:.1} LUFS", a.rate, a.ch, a.lufs());
                self.audio = Some(a);
                self.undo.clear();
                self.sel = (0, 0);
            }
            Ok(_) => self.status = "Use um WAV mono ou estéreo que não esteja vazio".into(),
            Err(e) => self.status = format!("Erro ao abrir: {e}"),
        }
    }

    fn export(&mut self) {
        let Some(a) = &self.audio else { return };
        let dialog = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_file_name("tratado.wav");
        if let Some(p) = dialog.save_file() {
            self.status = match a.save(&p) {
                Ok(()) => "Exportado em WAV 24 bits".into(),
                Err(e) => format!("Erro ao exportar: {e}"),
            };
        }
    }

    fn waveform(&mut self, ui: &mut egui::Ui) {
        let Some(au) = &self.audio else {
            ui.label("Abra um arquivo WAV para começar.");
            return;
        };
        let size = vec2(ui.available_width(), ui.available_height().max(150.0));
        let (resp, p) = ui.allocate_painter(size, Sense::click_and_drag());
        let r = resp.rect;
        let n = au.frames();
        let to_x = |f: usize| r.left() + f as f32 / n as f32 * r.width();
        if let Some(m) = resp.interact_pointer_pos() {
            let f = (((m.x - r.left()) / r.width()).clamp(0.0, 1.0) * n as f32) as usize;
            if resp.drag_started() {
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(m);
                self.anchor = (((origin.x - r.left()) / r.width()).clamp(0.0, 1.0) * n as f32) as usize;
            }
            if resp.dragged() { self.sel = (self.anchor.min(f), self.anchor.max(f)); }
            if resp.clicked() { self.sel = (0, 0); }
        }
        p.rect_filled(r, 4.0, Color32::from_rgb(18, 22, 30));
        if self.sel.1 > self.sel.0 {
            let s = Rect::from_min_max(pos2(to_x(self.sel.0), r.top()), pos2(to_x(self.sel.1), r.bottom()));
            p.rect_filled(s, 0.0, Color32::from_rgb(50, 70, 110));
        }
        let cols = r.width() as usize;
        for x in 0..cols {
            let (a, b) = (x * n / cols, ((x + 1) * n / cols).min(n));
            let slice = &au.data[a * au.ch..b.max(a) * au.ch];
            let peak = slice.iter().fold(0.0f32, |m, s| m.max(s.abs())).min(1.0);
            let h = peak * r.height() * 0.48;
            let px = r.left() + x as f32;
            p.line_segment([pos2(px, r.center().y - h), pos2(px, r.center().y + h)],
                Stroke::new(1.0, Color32::from_rgb(80, 200, 170)));
        }
        if let Some((sink, t, from)) = &self.play {
            if !sink.empty() {
                let pos = from + (t.elapsed().as_secs_f32() * au.rate as f32) as usize;
                p.vline(to_x(pos.min(n)), r.y_range(), Stroke::new(2.0, Color32::YELLOW));
                ui.ctx().request_repaint();
            }
        }
    }
}

/// Cadeia completa de voz no arquivo inteiro
fn preset(a: &mut Audio, alvo: f32, gate: bool) {
    a.highpass(80.0);
    if gate { a.gate(-45.0, 12.0); }
    a.deess(-28.0);
    a.compress(-20.0, 3.0);
    a.normalize(alvo, -1.0);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Abrir").clicked() { self.open(); }
                if ui.button("Exportar").clicked() { self.export(); }
                ui.separator();
                if ui.button("▶ Tocar").clicked() { self.start(); }
                if ui.button("■ Parar").clicked() { self.stop(); }
                if ui.button("Desfazer").clicked() {
                    self.stop();
                    if let Some(a) = self.undo.pop() { self.audio = Some(a); self.sel = (0, 0); }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Editar:");
                let has_sel = self.sel.1 > self.sel.0;
                if ui.add_enabled(has_sel, egui::Button::new("Cortar")).clicked() {
                    self.edit(|au, a, b| { au.data.drain(a * au.ch..b * au.ch); });
                    self.sel = (0, 0);
                }
                if ui.add_enabled(has_sel, egui::Button::new("Manter seleção")).clicked() {
                    self.edit(|au, a, b| au.data = au.data[a * au.ch..b * au.ch].to_vec());
                    self.sel = (0, 0);
                }
                if ui.add_enabled(has_sel, egui::Button::new("Silenciar")).clicked() {
                    self.edit(|au, a, b| au.data[a * au.ch..b * au.ch].fill(0.0));
                }
                if ui.button("Fade in").clicked() { self.edit(|au, a, b| au.fade(a, b, true)); }
                if ui.button("Fade out").clicked() { self.edit(|au, a, b| au.fade(a, b, false)); }
                if ui.button("+1 dB").clicked() { self.edit(|au, _, _| au.gain(lin(1.0))); }
                if ui.button("-1 dB").clicked() { self.edit(|au, _, _| au.gain(lin(-1.0))); }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Tratar (arquivo todo):");
                if ui.button("Remover ronco").clicked() { self.edit(|au, _, _| au.highpass(80.0)); }
                if ui.button("Reduzir ruído nas pausas").clicked() { self.edit(|au, _, _| au.gate(-45.0, 12.0)); }
                if ui.button("De-esser").clicked() { self.edit(|au, _, _| au.deess(-28.0)); }
                if ui.button("Compressor").clicked() { self.edit(|au, _, _| au.compress(-20.0, 3.0)); }
                if ui.button("★ YouTube (-14 LUFS)").clicked() { self.edit(|au, _, _| preset(au, -14.0, true)); }
                if ui.button("★ Dublagem (-23 LUFS)").clicked() { self.edit(|au, _, _| preset(au, -23.0, false)); }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| ui.label(&self.status));
        egui::CentralPanel::default().show(ctx, |ui| self.waveform(ui));
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native("Estúdio de Áudio", Default::default(), Box::new(|_| Box::<App>::default()))
}
