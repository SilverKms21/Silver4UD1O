//! Janela de configuração de cada efeito e preset
use super::*;
use dsp::Band;
use eframe::egui;

/// (nome em português, em inglês, mínimo, máximo, padrão, unidade)
type P = (&'static str, &'static str, f32, f32, f32, &'static str);
pub struct Fx { pt: &'static str, en: &'static str, params: &'static [P], run: fn(&mut Audio, &[f32]) }

pub(super) fn txt(pt: &'static str, en: &'static str) -> &'static str { if welcome::english() { en } else { pt } }

const fn preset(d: [f32; 9]) -> [P; 9] {
    [
        ("Volume final", "Target loudness", -30.0, -9.0, d[0], " LUFS"),
        ("Redução de ruído", "Noise reduction", 0.0, 2.0, d[1], ""),
        ("Corte de graves", "Low cut", 40.0, 150.0, d[2], " Hz"),
        ("Graves (160 Hz)", "Bass (160 Hz)", -6.0, 6.0, d[3], " dB"),
        ("Médios (300 Hz)", "Low mids (300 Hz)", -6.0, 6.0, d[4], " dB"),
        ("Presença (4 kHz)", "Presence (4 kHz)", -6.0, 6.0, d[5], " dB"),
        ("Brilho (10 kHz)", "Air (10 kHz)", -6.0, 6.0, d[6], " dB"),
        ("Limiar do de-esser", "De-esser threshold", -40.0, -10.0, d[7], " dB"),
        ("Compressão", "Compression ratio", 1.0, 8.0, d[8], ":1"),
    ]
}

fn eq(a: &mut Audio, g: &[f32]) {
    a.eq(Band::LowShelf, 160.0, g[0], 0.7);
    a.eq(Band::Peak, 300.0, g[1], 1.0);
    a.eq(Band::Peak, 4000.0, g[2], 0.9);
    a.eq(Band::HighShelf, 10000.0, g[3], 0.7);
}

fn chain(a: &mut Audio, v: &[f32]) {
    a.highpass(v[2]);
    if v[1] > 0.0 { a.denoise(v[1], -18.0); }
    eq(a, &v[3..7]);
    a.leveled(|a| {
        a.deess(v[7]);
        a.compress(-24.0, v[8]);
    });
    a.normalize(v[0], -1.0);
}

pub const LIST: &[Fx] = &[
    Fx { pt: "★ YouTube", en: "★ YouTube", run: chain, params: &preset([-14.0, 1.0, 75.0, 0.0, -2.5, 3.0, 2.0, -28.0, 3.0]) },
    Fx { pt: "★ Podcast", en: "★ Podcast", run: chain, params: &preset([-16.0, 1.0, 75.0, 3.0, 0.0, -1.5, 0.0, -28.0, 3.0]) },
    Fx { pt: "★ Dublagem", en: "★ Dubbing", run: chain, params: &preset([-23.0, 0.7, 75.0, 0.0, -1.5, 0.0, 0.0, -28.0, 2.0]) },
    Fx { pt: "★ Voz de rádio", en: "★ Radio voice", run: chain, params: &preset([-16.0, 1.0, 75.0, 3.0, -2.5, 2.0, 2.0, -28.0, 4.5]) },
    Fx { pt: "Redução de ruído", en: "Noise reduction",
        params: &[("Força", "Strength", 0.0, 2.0, 1.0, ""), ("Atenuação máxima", "Max attenuation", -40.0, -6.0, -18.0, " dB")],
        run: |a, v| a.denoise(v[0], v[1]) },
    Fx { pt: "Remover ronco", en: "Remove rumble",
        params: &[("Cortar abaixo de", "Cut below", 40.0, 200.0, 80.0, " Hz")],
        run: |a, v| a.highpass(v[0]) },
    Fx { pt: "Equalizador", en: "Equalizer",
        params: &[("Graves", "Bass", -12.0, 12.0, 0.0, " dB"), ("Médios", "Mids", -12.0, 12.0, 0.0, " dB"),
            ("Presença", "Presence", -12.0, 12.0, 0.0, " dB"), ("Brilho", "Air", -12.0, 12.0, 0.0, " dB")],
        run: |a, v| { eq(a, v); a.limit(-1.0); } },
    Fx { pt: "De-esser", en: "De-esser",
        params: &[("Limiar", "Threshold", -40.0, -10.0, -28.0, " dB")],
        run: |a, v| a.leveled(|a| a.deess(v[0])) },
    Fx { pt: "Compressor", en: "Compressor",
        params: &[("Limiar", "Threshold", -40.0, -6.0, -24.0, " dB"), ("Razão", "Ratio", 1.0, 10.0, 3.0, ":1")],
        run: |a, v| a.leveled(|a| a.compress(v[0], v[1])) },
    Fx { pt: "Normalizar", en: "Normalize",
        params: &[("Volume final", "Target loudness", -30.0, -9.0, -16.0, " LUFS"), ("Pico máximo", "Peak ceiling", -9.0, 0.0, -1.0, " dB")],
        run: |a, v| a.normalize(v[0], v[1]) },
    Fx { pt: "Ganho", en: "Gain",
        params: &[("Ganho", "Gain", -24.0, 24.0, 0.0, " dB")],
        run: |a, v| { a.gain(lin(v[0])); a.limit(-0.1); } },
    Fx { pt: "Efeito telefone", en: "Telephone effect",
        params: &[("Corte de graves", "Low cut", 100.0, 800.0, 350.0, " Hz"), ("Corte de agudos", "High cut", 2000.0, 6000.0, 3400.0, " Hz")],
        run: |a, v| for _ in 0..2 { a.highpass(v[0]); a.eq(Band::LowPass, v[1], 0.0, 0.707); } },
    Fx { pt: "Efeito sala (reverb)", en: "Room reverb",
        params: &[("Quantidade", "Amount", 0.0, 1.0, 0.25, "")],
        run: |a, v| { a.room(v[0]); a.limit(-1.0); } },
    Fx { pt: "Fade in", en: "Fade in", params: &[], run: |a, _| a.fade(0, a.frames(), true) },
    Fx { pt: "Fade out", en: "Fade out", params: &[], run: |a, _| a.fade(0, a.frames(), false) },
    Fx { pt: "Silenciar", en: "Silence", params: &[], run: |a, _| a.data.fill(0.0) },
];

pub fn defaults() -> Vec<Vec<f32>> {
    LIST.iter().map(|f| f.params.iter().map(|p| p.4).collect()).collect()
}

impl App {
    pub fn fx_menu(&mut self, ui: &mut egui::Ui) {
        for (i, fx) in LIST.iter().enumerate() {
            if i == 4 || i == 13 { ui.separator(); }
            if ui.button(txt(fx.pt, fx.en)).clicked() {
                ui.close_menu();
                if fx.params.is_empty() { self.effect(|a| (fx.run)(a, &[])); }
                else { self.fx_open = Some(i); }
            }
        }
    }

    /// Toca até 10 s do trecho com o efeito, sem alterar a faixa
    fn preview(&mut self, i: usize) {
        let Some((a, b)) = self.range() else { return };
        self.stop();
        self.open_output();
        let au = &self.tracks[self.active].audio;
        let b = b.min(a + 10 * au.rate as usize);
        let mut part = Audio { data: au.data[a * au.ch..b * au.ch].to_vec(), ch: au.ch, rate: au.rate };
        (LIST[i].run)(&mut part, &self.fx_values[i]);
        let Some((_, handle)) = &self.out else { return };
        if let Ok(sink) = Sink::try_new(handle) {
            sink.append(SamplesBuffer::new(part.ch as u16, part.rate, part.data));
            self.play = Some((sink, Instant::now(), a));
        }
    }

    pub fn fx_window(&mut self, ctx: &egui::Context) {
        let Some(mut i) = self.fx_open else { return };
        if self.fx_values.len() != LIST.len() { self.fx_values = defaults(); }
        let (mut open, mut apply, mut undo, mut listen, mut halt) = (true, false, false, false, false);
        let range = self.range();
        let seconds = range.map_or(0.0, |(a, b)| (b - a) as f32 / self.rate.max(1) as f32);
        let track = self.tracks.get(self.active).map(|t| t.name.clone()).unwrap_or_default();
        egui::Window::new(txt("Efeitos", "Effects")).id(egui::Id::new("fx")).open(&mut open)
            .collapsible(true).resizable(false)
            .show(ctx, |ui| {
                ui.set_width(640.0); // largura fixa
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        egui::ScrollArea::vertical().id_source("fx_list").max_height(430.0).show(ui, |ui| {
                            for (n, fx) in LIST.iter().enumerate() {
                                let title = match n {
                                    0 => Some("PRESETS"),
                                    4 => Some(txt("EFEITOS", "EFFECTS")),
                                    13 => Some(txt("EDIÇÃO", "EDIT")),
                                    _ => None,
                                };
                                if let Some(t) = title { ui.add_space(6.0); ui.small(t); }
                                if ui.selectable_label(n == i, txt(fx.pt, fx.en)).clicked() { i = n; }
                            }
                        });
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(420.0);
                        let fx = &LIST[i];
                        ui.heading(txt(fx.pt, fx.en));
                        ui.small(if range.is_some() { format!("{track}  •  {seconds:.1}s") }
                            else { txt("Sem áudio na faixa ativa", "No audio in the active track").into() });
                        ui.separator();
                        for (p, v) in fx.params.iter().zip(self.fx_values[i].iter_mut()) {
                            ui.horizontal(|ui| {
                                ui.add_sized([150.0, 18.0], egui::Label::new(txt(p.0, p.1)));
                                ui.spacing_mut().slider_width = 170.0;
                                ui.add(egui::Slider::new(v, p.2..=p.3).suffix(p.5));
                            });
                        }
                        if fx.params.is_empty() { ui.label(txt("Este efeito não tem ajustes.", "This effect has no settings.")); }
                        ui.separator();
                        ui.horizontal(|ui| {
                            listen = ui.add_enabled(range.is_some(), egui::Button::new(txt("▶ Ouvir prévia", "▶ Preview"))).clicked();
                            halt = ui.button(txt("⏹ Parar", "⏹ Stop")).clicked();
                            if ui.button(txt("Restaurar padrão", "Reset")).clicked() {
                                for (p, v) in fx.params.iter().zip(self.fx_values[i].iter_mut()) { *v = p.4; }
                            }
                        });
                        ui.horizontal(|ui| {
                            apply = ui.add_enabled(range.is_some(), egui::Button::new(txt("✔ Aplicar", "✔ Apply"))).clicked();
                            undo = ui.button(txt("↺ Desfazer", "↺ Undo")).clicked();
                        });
                    });
                });
            });
        if halt { self.stop(); }
        if listen { self.preview(i); }
        if apply {
            let v = self.fx_values[i].clone();
            self.effect(|a| (LIST[i].run)(a, &v));
        }
        if undo { self.undo_last(); }
        self.fx_open = open.then_some(i);
    }
}
