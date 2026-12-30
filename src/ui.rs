use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke};

const SIDE: f32 = 180.0;
const ACCENT: Color32 = Color32::from_rgb(110, 140, 255);
const PANEL: Color32 = Color32::from_rgb(24, 27, 36);

pub fn theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.6);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.rounding = 8.0.into();
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| s.spacing.button_padding = vec2(10.0, 6.0));
}

fn time(s: f32) -> String { format!("{:02}:{:06.3}", (s / 60.0) as u32, s % 60.0) }

fn meter(ui: &mut egui::Ui, label: &str, peak: f32) {
    ui.label(label);
    let (r, _) = ui.allocate_exact_size(vec2(180.0, 10.0), Sense::hover());
    let level = ((db(peak) + 60.0) / 60.0).clamp(0.0, 1.0);
    let color = if peak > 0.89 { Color32::RED } else { Color32::from_rgb(70, 215, 140) };
    ui.painter().rect_filled(r, 5.0, Color32::from_gray(45));
    let fill = Rect::from_min_size(r.min, vec2(r.width() * level, r.height()));
    ui.painter().rect_filled(fill, 5.0, color);
}

impl App {
    fn position(&self) -> Option<usize> {
        let (sink, t, from) = self.play.as_ref()?;
        if sink.empty() { return None; }
        let now = self.paused.unwrap_or_else(Instant::now);
        Some(from + (now.duration_since(*t).as_secs_f32() * self.rate as f32) as usize)
    }

    fn pause(&mut self) {
        if self.rec.is_some() { return; }
        let Some((sink, t, _)) = self.play.as_mut() else { return };
        match self.paused.take() {
            Some(p) => { *t += p.elapsed(); sink.play(); }
            None => { self.paused = Some(Instant::now()); sink.pause(); }
        }
    }

    fn longest(&self) -> usize {
        self.tracks.iter().map(|t| t.audio.frames()).max().unwrap_or(0)
    }

    fn input_peak(&self) -> f32 {
        let Some(r) = &self.rec else { return 0.0 };
        let Ok(b) = r.buf.lock() else { return 0.0 };
        b.iter().rev().take(2048).fold(0.0f32, |m, s| m.max(s.abs())) * self.mic_gain
    }

    fn output_peak(&self) -> f32 {
        let Some(pos) = self.position() else { return 0.0 };
        let solo = self.tracks.iter().any(|t| t.solo);
        self.tracks.iter().filter(|t| !t.mute && (!solo || t.solo)).map(|t| {
            let d = &t.audio.data;
            let a = (pos * t.audio.ch).min(d.len());
            let b = (a + 2048).min(d.len());
            d[a..b].iter().fold(0.0f32, |m, s| m.max(s.abs())) * lin(t.vol)
        }).sum::<f32>() * self.out_vol
    }

    fn undo_last(&mut self) {
        self.stop();
        if let Some(t) = self.undo.pop() {
            self.tracks = t;
            self.active = self.active.min(self.tracks.len().saturating_sub(1));
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        egui::menu::bar(ui, |ui| {
            ui.label(RichText::new("Silver4UD1O").strong().size(18.0).color(ACCENT));
            ui.menu_button("Arquivo", |ui| {
                if ui.button("Importar WAV…").clicked() { ui.close_menu(); self.import(); }
                if ui.button("Exportar mixagem…").clicked() { ui.close_menu(); self.export(); }
            });
            ui.menu_button("Editar", |ui| {
                if ui.button("Desfazer  (Ctrl+Z)").clicked() { ui.close_menu(); self.undo_last(); }
                if ui.button("Recortar").clicked() { ui.close_menu(); self.copy(true); }
                if ui.button("Copiar").clicked() { ui.close_menu(); self.copy(false); }
                if ui.button("Colar").clicked() { ui.close_menu(); self.paste(); }
                if ui.button("Apagar  (Delete)").clicked() { ui.close_menu(); self.delete(); }
            });
            ui.menu_button("Faixas", |ui| {
                if ui.button("Remover faixa ativa").clicked() && self.active < self.tracks.len() {
                    ui.close_menu();
                    self.stop();
                    self.snapshot();
                    self.tracks.remove(self.active);
                    self.active = 0;
                }
            });
            ui.menu_button("Efeitos", |ui| {
                let list: [(&str, fn(&mut Audio)); 9] = [
                    ("Silenciar", |a| a.data.fill(0.0)),
                    ("Fade in", |a| a.fade(0, a.frames(), true)),
                    ("Fade out", |a| a.fade(0, a.frames(), false)),
                    ("Remover ronco", |a| a.highpass(80.0)),
                    ("Redutor de ruído", |a| a.gate(-45.0, 12.0)),
                    ("De-esser", |a| a.deess(-28.0)),
                    ("Compressor", |a| a.compress(-20.0, 3.0)),
                    ("★ Preset YouTube", |a| preset(a, -14.0, true)),
                    ("★ Preset Dublagem", |a| preset(a, -23.0, false)),
                ];
                for (name, f) in list {
                    if ui.button(name).clicked() { ui.close_menu(); self.effect(f); }
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let big = |ui: &mut egui::Ui, icon: &str, color: Color32, tip: &str| {
                let b = egui::Button::new(RichText::new(icon).size(22.0).color(color));
                ui.add(b.min_size(vec2(46.0, 40.0))).on_hover_text(tip).clicked()
            };
            let white = Color32::WHITE;
            if big(ui, "⏸", white, "Pausar") { self.pause(); }
            if big(ui, "▶", Color32::from_rgb(70, 215, 140), "Tocar (Espaço)") { self.stop(); self.start(); }
            if big(ui, "⏹", white, "Parar") { self.stop(); }
            if big(ui, "⏮", white, "Início") { self.stop(); self.sel = (0, 0); self.view = 0; }
            if big(ui, "⏭", white, "Fim") { self.stop(); let n = self.longest(); self.sel = (n, n); self.view = n; }
            if big(ui, "⏺", Color32::from_rgb(255, 85, 95), "Gravar") { self.record(); }
            ui.separator();
            if ui.button("✂ Recortar").clicked() { self.copy(true); }
            if ui.button("Copiar").clicked() { self.copy(false); }
            if ui.button("Colar").clicked() { self.paste(); }
            if ui.button("↺ Desfazer").clicked() { self.undo_last(); }
            ui.separator();
            if ui.button("🔍+").clicked() { self.zoom = (self.zoom * 2.0).min(512.0); self.view = self.sel.0; }
            if ui.button("🔍−").clicked() { self.zoom = (self.zoom / 2.0).max(1.0); }
            ui.separator();
            ui.vertical(|ui| {
                ui.horizontal(|ui| meter(ui, "🎤", self.input_peak()));
                ui.horizontal(|ui| meter(ui, "🔊", self.output_peak()));
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Microfone");
            egui::ComboBox::from_id_source("mic")
                .selected_text(self.mic.as_deref().unwrap_or("Padrão do sistema"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.mic, None, "Padrão do sistema");
                    for n in &self.mics {
                        ui.selectable_value(&mut self.mic, Some(n.clone()), n);
                    }
                });
            ui.add(egui::Slider::new(&mut self.mic_gain, 0.0..=2.0).text("ganho"));
            ui.add(egui::Slider::new(&mut self.out_vol, 0.0..=1.0).text("volume de saída"));
        });
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let span = ((self.longest().max(self.rate as usize * 30) as f32 / self.zoom) as usize).max(100);
        let max_view = self.longest().saturating_sub(span);
        self.view = self.view.min(max_view);
        let view = self.view;
        let rate = self.rate.max(1) as f32;
        let playing = self.position();

        ui.horizontal(|ui| {
            ui.allocate_space(vec2(SIDE, 24.0));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
            for i in 0..=8 {
                let x = r.left() + r.width() * i as f32 / 8.0;
                let s = (view as f32 + span as f32 * i as f32 / 8.0) / rate;
                ui.painter().vline(x, r.bottom() - 6.0..=r.bottom(), Stroke::new(1.0, Color32::GRAY));
                ui.painter().text(pos2(x + 3.0, r.top()), Align2::LEFT_TOP,
                    format!("{}:{:04.1}", (s / 60.0) as u32, s % 60.0), FontId::monospace(11.0), Color32::GRAY);
            }
        });

        egui::ScrollArea::vertical().drag_to_scroll(false).max_height(ui.available_height() - 24.0).show(ui, |ui| {
            if self.tracks.is_empty() { ui.label("Grave (⏺) ou importe um WAV pelo menu Arquivo."); }
            for i in 0..self.tracks.len() {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(SIDE, 150.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_min_width(SIDE);
                        let t = &mut self.tracks[i];
                        if ui.selectable_label(self.active == i, RichText::new(t.name.as_str()).strong()).clicked() {
                            self.active = i;
                        }
                        ui.horizontal(|ui| {
                            ui.toggle_value(&mut t.mute, "Mudo");
                            ui.toggle_value(&mut t.solo, "Solo");
                        });
                        ui.add(egui::Slider::new(&mut t.vol, -30.0..=12.0).text("dB"));
                        ui.add(egui::Slider::new(&mut t.pan, -1.0..=1.0).text("L/R"));
                        ui.small(format!("{}, {} Hz", if t.audio.ch == 1 { "Mono" } else { "Estéreo" }, t.audio.rate));
                    });
                    let (resp, p) = ui.allocate_painter(vec2(ui.available_width(), 150.0), Sense::click_and_drag());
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
                    p.rect_filled(r, 8.0, Color32::from_rgb(14, 16, 23));
                    if self.active == i {
                        let s = Rect::from_min_max(pos2(to_x(self.sel.0), r.top()), pos2(to_x(self.sel.1), r.bottom()));
                        p.rect_filled(s, 0.0, ACCENT.gamma_multiply(0.25));
                    }
                    let au = &self.tracks[i].audio;
                    let lane = r.height() / au.ch as f32;
                    let cols = r.width() as usize;
                    for c in 0..au.ch {
                        let mid = r.top() + lane * (c as f32 + 0.5);
                        p.hline(r.x_range(), mid, Stroke::new(1.0, Color32::from_gray(50)));
                        for x in 0..cols {
                            let a = view + x * span / cols;
                            let b = (view + (x + 1) * span / cols).min(au.frames());
                            if a >= b { continue; }
                            let h = au.data[a * au.ch + c..b * au.ch].iter().step_by(au.ch)
                                .fold(0.0f32, |m, s| m.max(s.abs())).min(1.0) * lane * 0.47;
                            p.vline(r.left() + x as f32, mid - h..=mid + h, Stroke::new(1.0, ACCENT));
                        }
                    }
                    p.vline(to_x(self.sel.0), r.y_range(), Stroke::new(1.0, Color32::WHITE));
                    if let Some(pos) = playing { p.vline(to_x(pos), r.y_range(), Stroke::new(2.0, Color32::YELLOW)); }
                });
                ui.add_space(6.0);
            }
        });
        ui.add(egui::Slider::new(&mut self.view, 0..=max_view).show_value(false).text("rolar"));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.play.is_some() || self.rec.is_some() { ctx.request_repaint(); }
        if let Some((s, ..)) = &self.play { s.set_volume(self.out_vol); }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if self.rec.is_some() || self.position().is_some() { self.stop(); } else { self.start(); }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) { self.delete(); }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) { self.undo_last(); }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            self.menus(ui);
            ui.separator();
            self.toolbar(ui);
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            let r = self.rate.max(1) as f32;
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Taxa: {} Hz", self.rate));
                ui.separator();
                ui.label("Posição");
                ui.monospace(time(self.position().unwrap_or(self.sel.0) as f32 / r));
                ui.separator();
                ui.label("Seleção");
                ui.monospace(format!("{} – {}", time(self.sel.0 as f32 / r), time(self.sel.1 as f32 / r)));
            });
            ui.small(&self.status);
        });
        egui::CentralPanel::default().show(ctx, |ui| self.timeline(ui));
    }
}
