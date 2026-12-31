//! Novo projeto, formatos de áudio (via FFmpeg), exportação e aparar
use super::*;
use super::fx::txt;
use eframe::egui;
use std::path::Path;
use std::process::Command;

pub const KINDS: [&str; 5] = ["wav", "mp3", "flac", "ogg", "m4a"];

#[derive(Clone, Copy)]
pub struct Format { pub kind: usize, pub ch: usize, pub depth: usize, pub kbps: usize }
impl Default for Format {
    fn default() -> Self { Format { kind: 0, ch: 2, depth: 24, kbps: 192 } }
}

fn ffmpeg(args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let out = Command::new("ffmpeg").args(["-y", "-loglevel", "error"]).args(args).output()
        .map_err(|_| txt("FFmpeg não encontrado (sudo apt install ffmpeg)", "FFmpeg not found (sudo apt install ffmpeg)").to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().into()) }
}

/// Abre WAV direto; os demais formatos passam pelo FFmpeg
pub fn load_any(p: &Path) -> Result<Audio, String> {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")) {
        if let Ok(a) = Audio::load(p) { return Ok(a); }
    }
    let tmp = std::env::temp_dir().join(format!("silver_in_{}.wav", std::process::id()));
    ffmpeg(&["-i".as_ref(), p.as_ref(), "-vn".as_ref(), "-ac".as_ref(), "2".as_ref(),
        "-c:a".as_ref(), "pcm_s24le".as_ref(), tmp.as_ref()])?;
    let a = Audio::load(&tmp).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(tmp);
    a
}

fn write(a: &Audio, p: &Path, f: Format) -> Result<(), String> {
    let kind = KINDS[f.kind];
    // WAV estéreo de 24 bits não precisa do FFmpeg
    if kind == "wav" && f.ch == 2 && f.depth == 24 { return a.save(p).map_err(|e| e.to_string()); }
    let tmp = std::env::temp_dir().join(format!("silver_out_{}.wav", std::process::id()));
    a.save(&tmp).map_err(|e| e.to_string())?;
    let (ch, rate) = (f.ch.to_string(), format!("{}k", f.kbps));
    let codec = match (kind, f.depth) {
        ("wav", 16) => "pcm_s16le", ("wav", 32) => "pcm_f32le", ("wav", _) => "pcm_s24le",
        ("mp3", _) => "libmp3lame", ("flac", _) => "flac", ("ogg", _) => "libvorbis", _ => "aac",
    };
    let mut args: Vec<&std::ffi::OsStr> = vec!["-i".as_ref(), tmp.as_ref(), "-ac".as_ref(), ch.as_ref(),
        "-c:a".as_ref(), codec.as_ref()];
    if matches!(kind, "mp3" | "ogg" | "m4a") { args.extend::<[&std::ffi::OsStr; 2]>(["-b:a".as_ref(), rate.as_ref()]); }
    args.push(p.as_ref());
    let result = ffmpeg(&args);
    let _ = std::fs::remove_file(&tmp);
    result
}

impl App {
    pub fn export(&mut self) {
        self.stop();
        let mut m = self.mix();
        if m.data.is_empty() { return; }
        m.gain(lin(self.master_db));
        let ext = KINDS[self.format.kind];
        let Some(p) = rfd::FileDialog::new().add_filter(ext, &[ext])
            .set_file_name(format!("mixagem.{ext}")).save_file() else { return };
        self.status = match write(&m, &p, self.format) {
            Ok(()) => format!("{}: {:.1} LUFS, {} {:.1} dBFS", tr("Exportado"), m.lufs(), tr("pico"), db(m.peak())),
            Err(e) => format!("{}: {e}", tr("Erro ao exportar")),
        };
    }

    /// Mantém só o trecho selecionado da faixa ativa (Ctrl+T)
    pub fn trim(&mut self) {
        if self.sel.1 <= self.sel.0 || self.rec.is_some() { return; }
        let Some((a, b)) = self.range() else { return };
        self.stop();
        self.snapshot();
        let t = &mut self.tracks[self.active];
        t.audio.data.truncate(b * t.audio.ch);
        t.audio.data[..a * t.audio.ch].fill(0.0);
        for c in &mut t.clips { *c = (c.0.max(a), c.1.min(b)); }
        t.clips.retain(|c| c.1 > c.0);
    }

    fn create_project(&mut self) {
        self.stop();
        self.autosave();
        self.tracks.clear();
        (self.project, self.active, self.sel, self.view) = (None, 0, (0, 0), 0);
        self.rate = self.new_rate;
        self.new_track();
        self.undo.clear();
        self.save_project(true); // pede o nome e a pasta
    }

    pub fn new_window(&mut self, ctx: &egui::Context) {
        if !self.new_open { return; }
        if self.new_rate == 0 { self.new_rate = 48000; }
        let (mut open, mut create) = (true, false);
        egui::Window::new(txt("Novo projeto", "New project")).open(&mut open)
            .collapsible(false).resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(txt("Modelo", "Template"));
                ui.horizontal(|ui| {
                    for (name, rate, kind, ch, depth, kbps) in [("YouTube", 48000, 0, 2, 24, 192),
                        ("Podcast", 44100, 1, 2, 16, 192), (txt("Dublagem", "Dubbing"), 48000, 0, 1, 24, 192)] {
                        if ui.button(name).clicked() {
                            self.new_rate = rate;
                            self.format = export::Format { kind, ch, depth, kbps };
                        }
                    }
                });
                ui.separator();
                let f = &mut self.format;
                ui.label(txt("Formato de exportação", "Export format"));
                ui.horizontal(|ui| {
                    for (i, k) in KINDS.iter().enumerate() { ui.selectable_value(&mut f.kind, i, k.to_uppercase()); }
                });
                ui.label(txt("Taxa de amostragem", "Sample rate"));
                ui.horizontal(|ui| {
                    for r in [44100, 48000, 96000] { ui.selectable_value(&mut self.new_rate, r, format!("{r} Hz")); }
                });
                ui.label(txt("Canais", "Channels"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut f.ch, 1, "Mono");
                    ui.selectable_value(&mut f.ch, 2, tr("Estéreo"));
                });
                if f.kind == 0 {
                    ui.label(txt("Resolução", "Bit depth"));
                    ui.horizontal(|ui| {
                        for d in [16, 24, 32] { ui.selectable_value(&mut f.depth, d, format!("{d} bits")); }
                    });
                } else if f.kind != 2 {
                    ui.label("Bitrate");
                    ui.horizontal(|ui| {
                        for k in [128, 192, 256, 320] { ui.selectable_value(&mut f.kbps, k, format!("{k} kbps")); }
                    });
                }
                ui.separator();
                create = ui.button(txt("Criar projeto", "Create project")).clicked();
            });
        if create { self.create_project(); }
        self.new_open = open && !create;
    }
}
