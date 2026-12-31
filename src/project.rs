//! Arquivo de projeto (.s4ud), salvamento automático, estado da interface e layouts
use super::*;
use eframe::egui;
use fx::txt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) fn autosave_path() -> PathBuf {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    Path::new(&home).join(".silver4ud1o_autosave.s4ud")
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    if n > b.len() { return None; }
    let (a, rest) = b.split_at(n);
    *b = rest;
    Some(a)
}
fn num(b: &mut &[u8]) -> Option<usize> { Some(u64::from_le_bytes(take(b, 8)?.try_into().ok()?) as usize) }
fn real(b: &mut &[u8]) -> Option<f32> { Some(f32::from_le_bytes(take(b, 4)?.try_into().ok()?)) }
fn put(o: &mut Vec<u8>, n: usize) { o.extend((n as u64).to_le_bytes()); }

fn parse(mut b: &[u8]) -> Option<(u32, Vec<Track>, export::Format)> {
    let b = &mut b;
    if take(b, 4)? != b"S4U1" { return None; }
    let rate = num(b)? as u32;
    let mut tracks = Vec::new();
    for _ in 0..num(b)? {
        let len = num(b)?;
        let name = String::from_utf8_lossy(take(b, len)?).into_owned();
        let (ch, vol, pan) = (num(b)?, real(b)?, real(b)?);
        let (mute, solo) = (num(b)? != 0, num(b)? != 0);
        let mut clips = Vec::new();
        for _ in 0..num(b)? { clips.push((num(b)?, num(b)?)); }
        let n = num(b)?;
        let data: Vec<f32> = take(b, n.checked_mul(4)?)?.chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if !(1..=2).contains(&ch) || rate == 0 || clips.iter().any(|&(s, e)| s > e || e > data.len() / ch) { return None; }
        tracks.push(Track { name, audio: Audio { data, ch, rate }, vol, pan, mute, solo, clips });
    }
    let mut f = export::Format::default(); // projetos antigos não têm este trecho
    if let (Some(kind), Some(ch), Some(depth), Some(kbps)) = (num(b), num(b), num(b), num(b)) {
        if kind < export::KINDS.len() { f = export::Format { kind, ch, depth, kbps }; }
    }
    Some((rate, tracks, f))
}

impl App {
    fn write_project(&self, p: &Path) -> std::io::Result<()> {
        let mut o = b"S4U1".to_vec();
        put(&mut o, self.rate as usize);
        put(&mut o, self.tracks.len());
        for t in &self.tracks {
            put(&mut o, t.name.len());
            o.extend(t.name.as_bytes());
            put(&mut o, t.audio.ch);
            o.extend(t.vol.to_le_bytes());
            o.extend(t.pan.to_le_bytes());
            put(&mut o, t.mute as usize);
            put(&mut o, t.solo as usize);
            put(&mut o, t.clips.len());
            for &(s, e) in &t.clips { put(&mut o, s); put(&mut o, e); }
            put(&mut o, t.audio.data.len());
            for s in &t.audio.data { o.extend(s.to_le_bytes()); }
        }
        let f = self.format;
        for n in [f.kind, f.ch, f.depth, f.kbps] { put(&mut o, n); }
        // grava num temporário e renomeia, para não corromper o arquivo anterior
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, o)?;
        std::fs::rename(tmp, p)
    }

    pub fn open_project(&mut self, p: &Path) {
        self.stop();
        let Some((rate, tracks, format)) = std::fs::read(p).ok().and_then(|b| parse(&b)) else {
            self.status = txt("Projeto inválido ou ilegível", "Invalid or unreadable project").into();
            return;
        };
        (self.rate, self.tracks, self.active, self.sel, self.view) = (rate, tracks, 0, (0, 0), 0);
        self.format = format;
        self.undo.clear();
        self.master.valid = false;
        if p == autosave_path() {
            self.project = None; // obriga a escolher um nome ao salvar
        } else {
            self.project = Some(p.into());
            self.remember(p);
        }
    }

    pub fn save_project(&mut self, ask: bool) {
        self.stop();
        let path = self.project.clone().filter(|_| !ask).or_else(|| {
            rfd::FileDialog::new().add_filter("Silver4UD1O", &["s4ud"])
                .set_file_name("projeto.s4ud").save_file()
        });
        let Some(p) = path else { return };
        match self.write_project(&p) {
            Ok(()) => {
                self.status = format!("{}: {}", txt("Projeto salvo", "Project saved"), p.display());
                self.project = Some(p.clone());
                self.remember(&p);
            }
            Err(e) => self.status = format!("{}: {e}", txt("Erro ao salvar", "Save failed")),
        }
    }

    pub fn autosave(&mut self) {
        if self.tracks.is_empty() { return; }
        match self.write_project(&autosave_path()) {
            Ok(()) => self.status = txt("Salvamento automático feito", "Autosaved").into(),
            Err(e) => self.status = format!("{}: {e}", txt("Falha no salvamento automático", "Autosave failed")),
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_secs(10)); // o relógio anda mesmo parado
        if let Some(r) = ctx.input(|i| i.viewport().inner_rect) { self.window = (r.width(), r.height()); }
        let last = *self.last_save.get_or_insert_with(Instant::now);
        if last.elapsed() >= Duration::from_secs(300) && self.rec.is_none() && self.drag.is_none() {
            self.autosave();
            self.save_config();
            self.last_save = Some(Instant::now());
        }
    }

    /// Encaixa na borda de um clipe próxima; senão, na grade da timeline
    pub fn snap(&self, f: usize) -> usize {
        if !self.snap_on || self.grid < 1.0 { return f; }
        self.tracks.iter().flat_map(|t| &t.clips).flat_map(|&(s, e)| [s, e])
            .filter(|&p| (p.abs_diff(f) as f32) <= self.tolerance)
            .min_by_key(|&p| p.abs_diff(f))
            .unwrap_or_else(|| ((f as f32 / self.grid).round() * self.grid) as usize)
    }

    pub fn project_menu(&mut self, ui: &mut egui::Ui) {
        let item = |ui: &mut egui::Ui, pt, en| {
            let hit = ui.button(txt(pt, en)).clicked();
            if hit { ui.close_menu(); }
            hit
        };
        if item(ui, "Novo projeto…", "New project…") { self.new_open = true; }
        if item(ui, "Abrir projeto…", "Open project…") {
            if let Some(p) = rfd::FileDialog::new().add_filter("Silver4UD1O", &["s4ud"]).pick_file() { self.open_project(&p); }
        }
        if item(ui, "Salvar  (Ctrl+S)", "Save  (Ctrl+S)") { self.save_project(false); }
        if item(ui, "Salvar como…", "Save as…") { self.save_project(true); }
        if item(ui, "Recuperar salvamento automático", "Recover autosave") { self.open_project(&autosave_path()); }
        ui.separator();
    }

    /// Linhas de configuração com o que foi ajustado na interface
    pub fn ui_state(&self) -> String {
        let bits = self.panel_bits().map(|b| (b as u8).to_string()).join(",");
        let mine: Vec<String> = self.my_layout.iter().map(f32::to_string).collect();
        let mut s = format!("view={bits}\nmine={}\nsnap={}\nlayout={}\nzoom={}\nmaster={}\nvol={}\ngain={}\nwindow={},{}\n",
            mine.join(","), self.snap_on as u8, ui::layout(), self.zoom, self.master_db, self.out_vol, self.mic_gain, self.window.0, self.window.1);
        for (i, v) in self.fx_values.iter().enumerate() {
            let list: Vec<String> = v.iter().map(f32::to_string).collect();
            s += &format!("fx{i}={}\n", list.join(","));
        }
        s
    }

    pub fn load_ui_line(&mut self, line: &str) {
        let Some((key, v)) = line.split_once('=') else { return };
        let list: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect();
        let Some(&first) = list.first() else { return };
        match key {
            "snap" => self.snap_on = first > 0.0,
            "view" => self.set_panel_bits(&list),
            "mine" => self.my_layout = list,
            "zoom" => self.zoom = first.clamp(1.0, 512.0),
            "master" => self.master_db = first.clamp(-30.0, 12.0),
            "vol" => self.out_vol = first.clamp(0.0, 1.0),
            "gain" => self.mic_gain = first.clamp(0.0, 2.0),
            "window" if list.len() == 2 => self.window = (first.max(600.0), list[1].max(400.0)),
            _ => {
                let Some(i) = key.strip_prefix("fx").and_then(|n| n.parse::<usize>().ok()) else { return };
                if self.fx_values.is_empty() { self.fx_values = fx::defaults(); }
                if let Some(slot) = self.fx_values.get_mut(i).filter(|s| s.len() == list.len()) { *slot = list; }
            }
        }
    }

    pub fn side_panel(&mut self, ctx: &egui::Context) {
        if (ui::layout() != 0) == self.rack_flip { return; }
        egui::SidePanel::left("rack").default_width(190.0).width_range(160.0..=340.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // painel de arquivos, como no Audition e no navegador do FL Studio
                ui.strong(txt("Arquivos", "Files"));
                let mut chosen = None;
                for p in &self.recent {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    if ui.link(name.as_ref()).clicked() { chosen = Some(p.clone()); }
                }
                if let Some(p) = chosen { self.import_path(p); }
                ui.separator();
                ui.strong(txt("Efeitos", "Effects"));
                self.fx_menu(ui);
            });
        });
    }

    /// Mixer com faders verticais (layout estilo FL Studio)
    pub fn mixer(&mut self, ctx: &egui::Context) {
        if (ui::layout() == 2) == self.mixer_flip { return; }
        if self.mixer_float {
            egui::Window::new("Mixer").resizable(false).show(ctx, |ui| self.mixer_body(ui));
        } else {
            egui::TopBottomPanel::bottom("mixer").show(ctx, |ui| self.mixer_body(ui));
        }
    }

    fn mixer_body(&mut self, ui: &mut egui::Ui) {
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong("Master");
                        ui.add(egui::Slider::new(&mut self.master_db, -30.0..=12.0).vertical());
                    });
                    for (i, t) in self.tracks.iter_mut().enumerate() {
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.label(format!("{} {}", tr("Faixa"), i + 1));
                            ui.add(egui::Slider::new(&mut t.vol, -30.0..=12.0).vertical());
                            ui.toggle_value(&mut t.mute, tr("Mudo"));
                        });
                    }
                });
            });
    }
}
