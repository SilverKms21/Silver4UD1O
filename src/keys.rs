//! Atalhos de teclado (inspirados no Adobe Audition e no FL Studio)
use super::*;
use super::fx::txt;
use eframe::egui::{self, Event, Key};

const HELP: &[(&str, &str, &str)] = &[
    ("Espaço", "Tocar / parar", "Play / stop"),
    ("R", "Gravar / parar", "Record / stop"),
    ("Home / End", "Início / fim", "Start / end"),
    ("← →", "Mover cursor (Shift: selecionar)", "Move cursor (Shift: select)"),
    ("Ctrl + ← →", "Borda de clipe anterior / próxima", "Previous / next clip edge"),
    ("↑ ↓", "Trocar faixa ativa", "Change active track"),
    ("= / -  e  0", "Zoom e ajustar à tela", "Zoom and fit"),
    ("S / J", "Separar / juntar clipe", "Split / join clip"),
    ("Delete", "Apagar seleção ou faixa selecionada", "Delete selection or selected track"),
    ("Faixa + ← → ↑ ↓", "Mover a faixa selecionada", "Move the selected track"),
    ("Esc", "Soltar a faixa", "Deselect track"),
    ("Ctrl + X C V A", "Recortar, copiar, colar, selecionar faixa", "Cut, copy, paste, select track"),
    ("Ctrl + Z S O", "Desfazer, salvar, abrir", "Undo, save, open"),
    ("M / L", "Mudo / solo", "Mute / solo"),
    ("N", "Snap", "Snap"),
    ("F5 F6 F9", "Só a timeline, efeitos, mixer", "Timeline only, effects, mixer"),
    ("Shift + R", "Gravar em faixa nova", "Record on a new track"),
    ("Ctrl + T / E", "Aparar seleção / exportar", "Trim selection / export"),
    ("F11", "Tela cheia", "Full screen"),
    ("F1", "Esta ajuda", "This help"),
];

impl App {
    fn edge(&self, forward: bool) -> usize {
        let at = self.sel.0;
        let edges = self.tracks.iter().flat_map(|t| &t.clips).flat_map(|&(s, e)| [s, e]).chain([0]);
        if forward { edges.filter(|&p| p > at).min() } else { edges.filter(|&p| p < at).max() }.unwrap_or(at)
    }

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        self.help_window(ctx);
        if ctx.wants_keyboard_input() { return; } // digitando em um campo
        let (cmd, shift, events) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift, i.events.clone()));
        let hit = |k: Key| ctx.input(|i| i.key_pressed(k));
        for e in events {
            match e {
                Event::Copy | Event::Cut => {
                    let cut = matches!(e, Event::Cut);
                    if self.track_selected {
                        self.track_clip = self.tracks.get(self.active).cloned();
                        if cut { self.remove_active_track(); }
                    } else {
                        self.track_clip = None;
                        self.copy(cut);
                    }
                    // o "colar" do sistema só dispara se a área de transferência tiver texto
                    ctx.output_mut(|o| o.copied_text = "Silver4UD1O".into());
                }
                Event::Paste(_) => if self.track_clip.is_some() { self.paste_track() } else { self.paste() },
                _ => {}
            }
        }
        if cmd {
            if hit(Key::Z) { self.undo_last(); }
            if hit(Key::T) { self.trim(); }
            if hit(Key::E) { self.export(); }
            if hit(Key::S) { self.save_project(shift); }
            if hit(Key::O) {
                if let Some(p) = rfd::FileDialog::new().add_filter("Silver4UD1O", &["s4ud"]).pick_file() { self.open_project(&p); }
            }
            if hit(Key::A) {
                if let Some(t) = self.tracks.get(self.active) { self.sel = (0, t.audio.frames()); }
            }
            if hit(Key::ArrowLeft) { let p = self.edge(false); self.seek(p); }
            if hit(Key::ArrowRight) { let p = self.edge(true); self.seek(p); }
            return;
        }
        let busy = self.rec.is_some() || self.position().is_some();
        if hit(Key::Space) { if busy { self.stop(); } else { self.start(); } }
        if hit(Key::R) {
            if self.rec.is_some() { self.stop(); }
            else {
                if shift { self.new_track(); } // Shift+R grava em uma faixa nova
                self.record();
            }
        }
        if hit(Key::Home) { self.seek(0); self.view = 0; }
        if hit(Key::End) { let n = self.longest(); self.seek(n); self.view = n; }

        let step = (self.grid as usize).max(1);
        for (key, forward) in [(Key::ArrowLeft, false), (Key::ArrowRight, true)] {
            if !hit(key) { continue; }
            // faixa ou clipe selecionado: as setas movem o áudio no tempo
            if self.track_selected { self.shift_track(forward, step); continue; }
            if let (false, Some(k)) = (shift, self.selected_clip()) {
                let t = &self.tracks[self.active];
                let (s, e) = t.clips[k];
                let want = if forward { s + step } else { s.saturating_sub(step) };
                let to = clips::free_pos(&t.clips, e - s, want, Some(k));
                self.move_clip(self.active, k, self.active, to);
                continue;
            }
            let move_by = |p: usize| if forward { p + step } else { p.saturating_sub(step) };
            if shift { self.sel.1 = move_by(self.sel.1.max(self.sel.0)).max(self.sel.0); }
            else { let p = move_by(self.sel.0); self.seek(p); }
        }
        if hit(Key::Escape) { self.track_selected = false; }
        if self.track_selected {
            if hit(Key::ArrowUp) { self.reorder_track(false); }
            if hit(Key::ArrowDown) { self.reorder_track(true); }
        } else {
        if hit(Key::ArrowUp) { self.active = self.active.saturating_sub(1); }
        if hit(Key::ArrowDown) { self.active = (self.active + 1).min(self.tracks.len().saturating_sub(1)); }
        }

        if hit(Key::Equals) || hit(Key::Plus) { self.zoom = (self.zoom * 1.5).min(512.0); self.view = self.sel.0; }
        if hit(Key::Minus) { self.zoom = (self.zoom / 1.5).max(1.0); }
        if hit(Key::Num0) { self.zoom = 1.0; self.view = 0; }
        if hit(Key::S) { self.split(); }
        if hit(Key::J) {
            let at = self.sel.0;
            let k = self.tracks.get(self.active).and_then(|t| t.clips.iter().position(|c| at >= c.0 && at <= c.1));
            if let Some(k) = k { self.join(self.active, k); }
        }
        if hit(Key::Delete) { if self.track_selected { self.remove_active_track(); } else { self.delete(); } }
        if hit(Key::N) { self.snap_on = !self.snap_on; }
        if let Some(t) = self.tracks.get_mut(self.active) {
            if hit(Key::M) { t.mute = !t.mute; }
            if hit(Key::L) { t.solo = !t.solo; }
        }
        if hit(Key::F5) {
            // esconde os dois painéis, deixando a timeline com todo o espaço
            self.rack_flip = ui::layout() != 0;
            self.mixer_flip = ui::layout() == 2;
        }
        if hit(Key::F6) { self.rack_flip = !self.rack_flip; }
        if hit(Key::F9) { self.mixer_flip = !self.mixer_flip; }
        if hit(Key::F11) {
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
        }
        if hit(Key::F1) { self.help = !self.help; }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        egui::Window::new(txt("Atalhos (F1)", "Shortcuts (F1)")).open(&mut self.help)
            .collapsible(false).resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("keys").striped(true).num_columns(2).show(ui, |ui| {
                    for (key, pt, en) in HELP {
                        ui.monospace(*key);
                        ui.label(txt(pt, en));
                        ui.end_row();
                    }
                });
            });
    }
}
