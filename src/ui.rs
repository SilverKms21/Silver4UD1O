use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke};

const SIDE: f32 = 200.0;
const CLIP_COLORS: [Color32; 3] = [
    Color32::from_rgb(60, 105, 225),
    Color32::from_rgb(20, 145, 120),
    Color32::from_rgb(150, 80, 200),
];

pub fn layout() -> usize { 0 } // só o layout original

/// Cor de destaque
fn accent() -> Color32 { Color32::from_rgb(110, 140, 255) }

pub fn theme(ctx: &egui::Context, light: bool) {
    let rgb = Color32::from_rgb;
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = if light { rgb(238, 240, 246) } else { rgb(24, 27, 36) };
    v.extreme_bg_color = if light { Color32::WHITE } else { rgb(14, 16, 23) };
    v.faint_bg_color = if light { rgb(218, 222, 234) } else { rgb(36, 40, 54) };
    v.warn_fg_color = if light { rgb(205, 105, 0) } else { Color32::YELLOW }; // cursor
    v.selection.bg_fill = accent().gamma_multiply(0.6);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.rounding = 8.0.into();
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| s.spacing.button_padding = vec2(10.0, 6.0));
}

/// Botão com ícone Papirus, colorido conforme o tema
fn tool(ui: &mut egui::Ui, icon: egui::ImageSource<'static>, text: &str) -> bool {
    let color = ui.visuals().strong_text_color();
    let img = egui::Image::new(icon).fit_to_exact_size(vec2(18.0, 18.0)).tint(color);
    let text = text.trim_start_matches(['✂', '↺', '+', ' ']);
    let button = if text.is_empty() { egui::Button::image(img) } else { egui::Button::image_and_text(img, text) };
    ui.add(button).clicked()
}

fn toggle(ui: &mut egui::Ui, icon: egui::ImageSource<'static>, on: &mut bool, tip: &str) {
    let color = if *on { accent() } else { ui.visuals().strong_text_color() };
    let img = egui::Image::new(icon).fit_to_exact_size(vec2(18.0, 18.0)).tint(color);
    if ui.add(egui::Button::image(img).selected(*on)).on_hover_text(tip).clicked() { *on = !*on; }
}

fn time(s: f32) -> String { format!("{:02}:{:06.3}", (s / 60.0) as u32, s % 60.0) }

fn meter(ui: &mut egui::Ui, label: &str, peak: f32) {
    ui.label(label);
    let (r, _) = ui.allocate_exact_size(vec2(180.0, 10.0), Sense::hover());
    let level = ((db(peak) + 60.0) / 60.0).clamp(0.0, 1.0);
    let color = if peak > 0.89 { Color32::RED } else { Color32::from_rgb(70, 215, 140) };
    ui.painter().rect_filled(r, 0.0, ui.visuals().widgets.inactive.bg_fill);
    let fill = Rect::from_min_size(r.min, vec2(r.width() * level, r.height()));
    ui.painter().rect_filled(fill, 5.0, color);
}

impl App {
    pub(super) fn position(&self) -> Option<usize> {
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

    pub(super) fn longest(&self) -> usize {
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

    pub(super) fn undo_last(&mut self) {
        self.stop();
        if let Some(t) = self.undo.pop() {
            self.tracks = t;
            self.active = self.active.min(self.tracks.len().saturating_sub(1));
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        egui::menu::bar(ui, |ui| {
            if ui.button(if self.light { tr("🌙 Escuro") } else { tr("☀ Claro") }).clicked() {
                self.light = !self.light;
                theme(ui.ctx(), self.light);
                self.save_config();
            }
            ui.menu_button(super::fx::txt("Janelas", "Windows"), |ui| {
                if ui.button(tr("Boas-vindas")).clicked() { self.welcome = true; ui.close_menu(); }
                if ui.button(tr("Efeitos")).clicked() { self.fx_open.get_or_insert(0); ui.close_menu(); }
                if ui.button(super::fx::txt("Atalhos  (F1)", "Shortcuts  (F1)")).clicked() { self.help = true; ui.close_menu(); }
            });
            ui.menu_button(super::fx::txt("Exibir", "View"), |ui| self.view_menu(ui));
            ui.menu_button(tr("Arquivo"), |ui| {
                self.project_menu(ui);
                if ui.button(tr("Importar WAV…")).clicked() { ui.close_menu(); self.import(); }
                if ui.button(tr("Exportar mixagem…")).clicked() { ui.close_menu(); self.export(); }
            });
            ui.menu_button(tr("Editar"), |ui| {
                if ui.button(tr("Desfazer  (Ctrl+Z)")).clicked() { ui.close_menu(); self.undo_last(); }
                if ui.button(tr("Recortar")).clicked() { ui.close_menu(); self.copy(true); }
                if ui.button(tr("Copiar")).clicked() { ui.close_menu(); self.copy(false); }
                if ui.button(tr("Colar")).clicked() { ui.close_menu(); self.paste(); }
                if ui.button(tr("Apagar  (Delete)")).clicked() { ui.close_menu(); self.delete(); }
            });
            ui.menu_button(tr("Faixas"), |ui| {
                if ui.button(tr("Remover faixa ativa")).clicked() && self.active < self.tracks.len() {
                    ui.close_menu();
                    self.stop();
                    self.snapshot();
                    self.tracks.remove(self.active);
                    self.active = 0;
                }
            });
            ui.menu_button(tr("Efeitos"), |ui| {
                self.fx_menu(ui);
            });
            if self.tracks.is_empty() && self.rec.is_none() {
                ui.separator();
                ui.weak(tr("Grave (⏺) ou importe um WAV pelo menu Arquivo."));
            }
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let big = |ui: &mut egui::Ui, icon: egui::ImageSource<'static>, color: Color32, tip: &str| {
                let img = egui::Image::new(icon).fit_to_exact_size(vec2(24.0, 24.0)).tint(color);
                let b = egui::Button::image(img);
                ui.add(b.min_size(vec2(46.0, 40.0))).on_hover_text(tip).clicked()
            };
            let white = ui.visuals().strong_text_color();
            if big(ui, egui::include_image!("../icons/media-playback-pause.svg"), white, tr("Pausar")) { self.pause(); }
            if big(ui, egui::include_image!("../icons/media-playback-start.svg"), Color32::from_rgb(70, 215, 140), tr("Tocar (Espaço)")) { self.stop(); self.start(); }
            if big(ui, egui::include_image!("../icons/media-playback-stop.svg"), white, tr("Parar")) { self.stop(); }
            if big(ui, egui::include_image!("../icons/media-skip-backward.svg"), white, tr("Início")) { self.stop(); self.sel = (0, 0); self.view = 0; }
            if big(ui, egui::include_image!("../icons/media-skip-forward.svg"), white, tr("Fim")) { self.stop(); let n = self.longest(); self.sel = (n, n); self.view = n; }
            if big(ui, egui::include_image!("../icons/media-record.svg"), Color32::from_rgb(255, 85, 95), tr("Gravar")) { self.record(); }
            ui.separator();
            if tool(ui, egui::include_image!("../icons/list-add.svg"), tr("+ Faixa")) { self.new_track(); }
            if tool(ui, egui::include_image!("../icons/edit-cut.svg"), tr("✂ Dividir (S)")) { self.split(); }
            if tool(ui, egui::include_image!("../icons/edit-cut.svg"), tr("Recortar")) { self.copy(true); }
            if tool(ui, egui::include_image!("../icons/edit-copy.svg"), tr("Copiar")) { self.copy(false); }
            if tool(ui, egui::include_image!("../icons/edit-paste.svg"), tr("Colar")) { self.paste(); }
            if tool(ui, egui::include_image!("../icons/edit-undo.svg"), tr("↺ Desfazer")) { self.undo_last(); }
            ui.separator();
            if tool(ui, egui::include_image!("../icons/zoom-in.svg"), "") { self.zoom = (self.zoom * 2.0).min(512.0); self.view = self.sel.0; }
            if tool(ui, egui::include_image!("../icons/zoom-out.svg"), "") { self.zoom = (self.zoom / 2.0).max(1.0); }
            ui.menu_button(RichText::new(format!("🎛 {}", tr("Efeitos"))), |ui| self.fx_menu(ui));
            ui.separator();
            ui.vertical(|ui| {
                ui.horizontal(|ui| meter(ui, "🎤", self.input_peak()));
                ui.horizontal(|ui| meter(ui, "🔊", self.output_peak()));
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Microfone"));
            egui::ComboBox::from_id_source("mic")
                .selected_text(self.mic.as_deref().unwrap_or(tr("Padrão do sistema")))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.mic, None, tr("Padrão do sistema"));
                    for n in &self.mics {
                        ui.selectable_value(&mut self.mic, Some(n.clone()), n);
                    }
                });
            ui.add(egui::Slider::new(&mut self.mic_gain, 0.0..=2.0).text(tr("ganho")));
            ui.add(egui::Slider::new(&mut self.out_vol, 0.0..=1.0).text(tr("volume de saída")));
        });
    }

    pub(super) fn head(&self) -> usize {
        match &self.rec {
            Some(rec) => rec.at + rec.peaks.len() * self.rate.max(1) as usize / 100,
            None => self.position().unwrap_or(self.sel.0),
        }
    }

    pub(super) fn seek(&mut self, f: usize) {
        if self.rec.is_some() { return; }
        let playing = self.position().is_some();
        self.stop();
        self.sel = (f, f);
        if playing { self.start(); }
    }

    fn ruler(&mut self, ui: &mut egui::Ui, width: f32, view: usize, span: usize, playing: Option<usize>) -> (Rect, usize, f32) {
        ui.horizontal(|ui| {
            ui.allocate_ui(vec2(SIDE, 44.0), |ui| {
                ui.set_width(SIDE);
                ui.horizontal(|ui| {
                    toggle(ui, egui::include_image!("../icons/snap.svg"), &mut self.snap_on, "Snap (N)");
                    if tool(ui, egui::include_image!("../icons/zoom-in.svg"), "") { self.zoom = (self.zoom * 2.0).min(512.0); self.view = self.sel.0; }
                    if tool(ui, egui::include_image!("../icons/zoom-out.svg"), "") { self.zoom = (self.zoom / 2.0).max(1.0); }
                    if tool(ui, egui::include_image!("../icons/fit.svg"), "") { self.zoom = 1.0; self.view = 0; }
                });
            });
            let (resp, p) = ui.allocate_painter(vec2(width, 44.0), Sense::click_and_drag());
            let r = resp.rect;
            let p = p.with_clip_rect(r);
            let rate = self.rate.max(1) as f32;
            let to_x = |f: f32| r.left() + (f - view as f32) / span as f32 * r.width();
            p.rect_filled(r, 0.0, ui.visuals().faint_bg_color);
            if self.sel.1 > self.sel.0 {
                let s = Rect::from_min_max(pos2(to_x(self.sel.0 as f32), r.top()), pos2(to_x(self.sel.1 as f32), r.bottom()));
                p.rect_filled(s, 0.0, accent().gamma_multiply(0.4));
            }
            // intervalo entre marcas, conforme o zoom
            let secs = span as f32 / rate;
            let step = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0]
                .into_iter().find(|s| secs / s <= 10.0).unwrap_or(1800.0);
            let mut n = (view as f32 / rate / step).floor();
            while n * step * rate <= (view + span) as f32 {
                let t = n * step;
                let x = to_x(t * rate);
                p.vline(x, r.bottom() - 12.0..=r.bottom(), Stroke::new(1.0_f32, Color32::GRAY));
                for k in 1..5 {
                    p.vline(to_x((t + step * k as f32 / 5.0) * rate), r.bottom() - 5.0..=r.bottom(),
                        Stroke::new(1.0_f32, Color32::DARK_GRAY));
                }
                p.text(pos2(x + 3.0, r.top() + 3.0), Align2::LEFT_TOP,
                    format!("{}:{:04.1}", (t / 60.0) as u32, t % 60.0), FontId::monospace(11.0), ui.visuals().text_color());
                n += 1.0;
            }
            let frame = |x: f32| view + (((x - r.left()) / r.width()).clamp(0.0, 1.0) * span as f32) as usize;
            let free = self.rec.is_none();
            let mouse = resp.interact_pointer_pos().filter(|_| free).map(|m| self.snap(frame(m.x)));
            // enquanto arrasta, o cursor segue o mouse
            let head = mouse.filter(|_| resp.dragged()).or(playing).unwrap_or(self.sel.0);
            if free && resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                if let Some(h) = resp.hover_pos() {
                    p.vline(h.x, r.y_range(), Stroke::new(1.0_f32, Color32::GRAY));
                }
            }
            let x = to_x(head as f32);
            let color = if free { ui.visuals().warn_fg_color } else { Color32::from_rgb(255, 85, 95) };
            p.vline(x, r.y_range(), Stroke::new(2.0_f32, color));
            p.add(egui::Shape::convex_polygon(
                vec![pos2(x - 7.0, r.top()), pos2(x + 7.0, r.top()), pos2(x, r.top() + 11.0)],
                color, Stroke::NONE));
            p.text(pos2(x + 8.0, r.center().y), Align2::LEFT_CENTER, time(head as f32 / rate),
                FontId::monospace(11.0), color);
            if resp.clicked() || resp.drag_stopped() {
                if let Some(f) = mouse { self.seek(f); }
            }
            (r, head, step * rate)
        }).inner
    }

    /// Processa só as amostras novas (picos a cada 10 ms); devolve o fim da gravação
    fn update_live(&mut self) -> usize {
        let project = self.rate.max(1) as usize;
        let gain = self.mic_gain;
        let Some(rec) = self.rec.as_mut() else { return 0 };
        let block = (rec.rate as usize / 100).max(1) * rec.ch;
        if let Ok(b) = rec.buf.lock() {
            while rec.done + block <= b.len() {
                let pk = b[rec.done..rec.done + block].iter().fold(0.0f32, |m, s| m.max(s.abs()));
                rec.peaks.push((pk * gain).min(1.0));
                rec.done += block;
            }
        }
        rec.at + rec.peaks.len() * project / 100
    }

    fn live(&self, ui: &mut egui::Ui, width: f32, view: usize, span: usize) {
        let Some(rec) = &self.rec else { return };
        ui.horizontal(|ui| {
            ui.allocate_ui(vec2(SIDE, 110.0), |ui| {
                ui.set_width(SIDE);
                ui.colored_label(Color32::RED, tr("⏺ Gravando"));
                ui.monospace(time(rec.peaks.len() as f32 / 100.0));
            });
            let (resp, p) = ui.allocate_painter(vec2(width, 110.0), Sense::hover());
            let r = resp.rect;
            p.rect_filled(r, 0.0, Color32::from_rgb(255, 60, 70).gamma_multiply(0.15));
            let per = (self.rate.max(1) as f32 / 100.0).max(1.0);
            for x in 0..r.width() as usize {
                let f = |x: usize| (view + x * span / r.width() as usize).saturating_sub(rec.at);
                if view + (x + 1) * span / r.width() as usize <= rec.at { continue; }
                let a = (f(x) as f32 / per) as usize;
                let b = ((f(x + 1) as f32 / per) as usize).max(a + 1).min(rec.peaks.len());
                if a >= b { continue; }
                let h = rec.peaks[a..b].iter().fold(0.0f32, |m, v| m.max(*v)) * 52.0;
                p.vline(r.left() + x as f32, r.center().y - h..=r.center().y + h,
                    Stroke::new(1.0_f32, Color32::from_rgb(255, 100, 110)));
            }
        });
    }

    fn master_view(&mut self, ui: &mut egui::Ui) {
        let key: Vec<_> = self.tracks.iter().map(|t| (t.vol, t.pan, t.mute, t.solo)).collect();
        // recalcula só quando algo muda e o mouse está solto
        if (!self.master.valid || key != self.master.key) && !ui.input(|i| i.pointer.any_down()) {
            let m = self.mix();
            let per = (m.data.len() / 1000).max(2);
            self.master = Master {
                peaks: m.data.chunks(per).map(|c| c.iter().fold(0.0f32, |a, s| a.max(s.abs()))).collect(),
                lufs: if m.data.is_empty() { -70.0 } else { m.lufs() },
                peak: m.peak(), key, valid: true,
            };
        }
        let gain = lin(self.master_db);
        ui.horizontal(|ui| {
            ui.allocate_ui(vec2(SIDE, 70.0), |ui| {
                ui.set_min_width(SIDE);
                ui.strong("MASTER");
                ui.add(egui::Slider::new(&mut self.master_db, -30.0..=12.0).text("dB"));
                let peak = db(self.master.peak * gain);
                let color = if peak > -1.0 { Color32::RED } else { ui.visuals().text_color() };
                ui.small(format!("{:.1} LUFS", self.master.lufs + self.master_db));
                ui.colored_label(color, format!("{} {:.1} dBFS", tr("pico"), peak));
            });
            ui.vertical(|ui| meter(ui, tr("Saída"), self.output_peak() * gain));
            let (resp, p) = ui.allocate_painter(vec2(ui.available_width(), 70.0), Sense::click());
            let r = resp.rect;
            p.rect_filled(r, 0.0, ui.visuals().extreme_bg_color);
            let n = self.master.peaks.len().max(1) as f32;
            for (i, v) in self.master.peaks.iter().enumerate() {
                let h = (v * gain).min(1.0) * 33.0;
                p.vline(r.left() + i as f32 / n * r.width(), r.center().y - h..=r.center().y + h,
                    Stroke::new(1.0_f32, Color32::from_rgb(70, 215, 140)));
            }
            let total = self.longest().max(1) as f32;
            let x = r.left() + (self.head() as f32 / total).min(1.0) * r.width();
            p.vline(x, r.y_range(), Stroke::new(2.0_f32, ui.visuals().warn_fg_color));
            if let Some(m) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
                self.seek(((m.x - r.left()) / r.width() * total) as usize);
            }
        });
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 { self.zoom = (self.zoom * zoom).clamp(1.0, 512.0); }
        let rec_end = self.update_live();
        let total = self.longest().max(rec_end);
        let span = ((total.max(self.rate as usize * 30) as f32 / self.zoom) as usize).max(100);
        let max_view = total.saturating_sub(span);
        // a visualização acompanha a gravação e a reprodução
        let head = if self.rec.is_some() { Some(rec_end) } else { self.position() };
        if let Some(h) = head {
            if h < self.view || h > self.view + span * 9 / 10 { self.view = h.saturating_sub(span / 10); }
        }
        self.view = self.view.min(max_view);
        let view = self.view;
        let playing = if self.rec.is_some() { Some(self.head()) } else { self.position() };

        let width = (ui.available_width() - SIDE - ui.spacing().item_spacing.x - 24.0).max(100.0);
        let (top, head, step) = self.ruler(ui, width, view, span, playing);
        self.grid = step / 5.0;
        self.tolerance = span as f32 / width * 8.0;
        if self.rec.is_some() { self.live(ui, width, view, span); }

        let area = egui::ScrollArea::vertical().auto_shrink([false, false]).drag_to_scroll(false).max_height(ui.available_height() - 24.0).show(ui, |ui| {
            let mut lanes: Vec<Rect> = Vec::new();
            let mut swap = None;
            let mut remove_track = None;
            for i in 0..self.tracks.len() {
                let shadow = ui.painter().add(egui::Shape::Noop);
                let card = ui.painter().add(egui::Shape::Noop);
                // cabeçalho: nome centralizado; arraste para trocar faixas de lugar
                let size = vec2(SIDE + ui.spacing().item_spacing.x + width, 24.0);
                let (bar, head_resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let name = &self.tracks[i].name;
                let mut title = format!("{} {}", tr("Faixa"), i + 1);
                if !name.starts_with("Faixa ") && !name.starts_with("Track ") {
                    title = format!("{title}  •  {}", name.chars().take(40).collect::<String>());
                }
                let fill = if self.active != i { ui.visuals().widgets.inactive.bg_fill }
                    else if self.track_selected { accent() }
                    else { accent().gamma_multiply(0.45) };
                ui.painter().rect_filled(bar, 8.0, fill);
                ui.painter().text(bar.center(), Align2::CENTER_CENTER, title,
                    FontId::proportional(14.0), ui.visuals().strong_text_color());
                if head_resp.clicked() { self.active = i; self.track_selected = true; }
                if head_resp.drag_started() { self.active = i; self.track_selected = true; self.track_drag = Some(i); }
                head_resp.on_hover_cursor(egui::CursorIcon::Grab);
                let row = ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(SIDE, 150.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(SIDE);
                        ui.spacing_mut().slider_width = 90.0;
                        let t = &mut self.tracks[i];
                        ui.horizontal(|ui| {
                            if tool(ui, egui::include_image!("../icons/up.svg"), "") && i > 0 { swap = Some((i, i - 1)); }
                            if tool(ui, egui::include_image!("../icons/down.svg"), "") { swap = Some((i, i + 1)); }
                            toggle(ui, egui::include_image!("../icons/mute.svg"), &mut t.mute, tr("Mudo"));
                            toggle(ui, egui::include_image!("../icons/solo.svg"), &mut t.solo, "Solo");
                        });
                        if tool(ui, egui::include_image!("../icons/delete.svg"), "") { remove_track = Some(i); }
                        ui.add(egui::Slider::new(&mut t.vol, -30.0..=12.0).text("dB"));
                        ui.add(egui::Slider::new(&mut t.pan, -1.0..=1.0).text("L/R"));
                        ui.small(format!("{}, {} Hz", if t.audio.ch == 1 { "Mono" } else { tr("Estéreo") }, t.audio.rate));
                    });
                    let (resp, p) = ui.allocate_painter(vec2(width, 150.0), Sense::click_and_drag());
                    let r = resp.rect;
                    lanes.push(r);
                    let frame = |x: f32| view + (((x - r.left()) / r.width()).clamp(0.0, 1.0) * span as f32) as usize;
                    let to_x = |f: usize| r.left() + (f as f32 - view as f32) / span as f32 * r.width();
                    if let Some(m) = resp.interact_pointer_pos() {
                        self.active = i;
                        self.track_selected = false;
                        let o = ui.input(|i| i.pointer.press_origin()).unwrap_or(m);
                        let f = frame(o.x);
                        // a barra no topo do clipe seleciona e arrasta; o resto seleciona trecho
                        let header = self.tracks[i].clips.iter().position(|&(s, e)| f >= s && f < e)
                            .filter(|_| o.y < r.top() + 18.0);
                        if let Some(k) = header {
                            let (s, e) = self.tracks[i].clips[k];
                            if resp.clicked() { self.sel = (s, e); }
                            if resp.drag_started() { self.drag = Some((i, k, f - s)); }
                        } else if self.drag.is_none() {
                            if resp.drag_started() { self.anchor = self.snap(f); }
                            if resp.dragged() {
                                let f = self.snap(frame(m.x));
                                self.sel = (self.anchor.min(f), self.anchor.max(f));
                            }
                            if resp.clicked() { let c = self.snap(frame(m.x)); self.sel = (c, c); }
                        }
                    }
                    if resp.secondary_clicked() {
                        if let Some(m) = resp.interact_pointer_pos() {
                            self.menu_at = (i, frame(m.x));
                            self.active = i;
                        }
                    }
                    resp.context_menu(|ui| {
                        let f = self.menu_at.1;
                        let clips = &self.tracks[i].clips;
                        let hit = clips.iter().position(|&(s, e)| f >= s && f < e);
                        let count = clips.len();
                        let range = hit.map(|k| clips[k]);
                        let item = |ui: &mut egui::Ui, on: bool, text: &str| ui.add_enabled(on, egui::Button::new(text)).clicked();

                        if item(ui, hit.is_some(), tr("Selecionar clipe")) {
                            if let Some(c) = range { self.sel = c; }
                            ui.close_menu();
                        }
                        if item(ui, count > 0, tr("Selecionar faixa inteira")) {
                            self.sel = (0, self.tracks[i].audio.frames());
                            ui.close_menu();
                        }
                        ui.separator();
                        if item(ui, range.is_some_and(|c| f > c.0), tr("Separar aqui")) {
                            self.sel = (f, f);
                            self.split();
                            ui.close_menu();
                        }
                        if item(ui, hit.is_some_and(|k| k + 1 < count), tr("Juntar com o próximo")) {
                            if let Some(k) = hit { self.join(i, k); }
                            ui.close_menu();
                        }
                        if item(ui, hit.is_some_and(|k| k > 0), tr("Juntar com o anterior")) {
                            if let Some(k) = hit { self.join(i, k - 1); }
                            ui.close_menu();
                        }
                        ui.separator();
                        if item(ui, hit.is_some(), tr("Remover clipe")) {
                            if let Some(k) = hit { self.remove_clip(i, k); }
                            ui.close_menu();
                        }
                        if item(ui, self.sel.1 > self.sel.0, tr("Remover trecho selecionado")) {
                            self.delete();
                            ui.close_menu();
                        }
                        if item(ui, true, tr("Remover faixa")) {
                            remove_track = Some(i);
                            ui.close_menu();
                        }
                    });
                    let p = p.with_clip_rect(r);
                    p.rect_filled(r, 0.0, ui.visuals().extreme_bg_color);
                    if self.active == i {
                        let s = Rect::from_min_max(pos2(to_x(self.sel.0), r.top()), pos2(to_x(self.sel.1), r.bottom()));
                        p.rect_filled(s, 0.0, accent().gamma_multiply(0.25));
                    }
                    for (k, &(s, e)) in self.tracks[i].clips.iter().enumerate() {
                        let x = |f: usize| r.left() + (f as f32 - view as f32) / span as f32 * r.width();
                        let body = Rect::from_min_max(pos2(x(s), r.top()), pos2(x(e), r.bottom()));
                        p.rect_filled(body, 0.0, CLIP_COLORS[k % 3].gamma_multiply(0.22));
                    }
                    let au = &self.tracks[i].audio;
                    let lane = r.height() / au.ch as f32;
                    let cols = r.width() as usize;
                    for c in 0..au.ch {
                        let mid = r.top() + lane * (c as f32 + 0.5);
                        p.hline(r.x_range(), mid, Stroke::new(1.0_f32, Color32::from_gray(50)));
                        for x in 0..cols {
                            let a = view + x * span / cols;
                            let b = (view + (x + 1) * span / cols).min(au.frames());
                            if a >= b { continue; }
                            let h = au.data[a * au.ch + c..b * au.ch].iter().step_by(au.ch)
                                .fold(0.0f32, |m, s| m.max(s.abs())).min(1.0) * lane * 0.47;
                            p.vline(r.left() + x as f32, mid - h..=mid + h, Stroke::new(1.0_f32, accent()));
                        }
                    }
                    let boxed = |s: usize, e: usize| Rect::from_min_max(pos2(to_x(s), r.top()), pos2(to_x(e), r.bottom()));
                    for (k, &(s, e)) in self.tracks[i].clips.iter().enumerate() {
                        let color = CLIP_COLORS[k % 3];
                        // a folga de 2 px de cada lado separa clipes encostados
                        let b = boxed(s, e).shrink2(vec2(2.0, 1.0));
                        if !b.is_positive() { continue; }
                        let head = Rect::from_min_size(b.min, vec2(b.width(), 18.0));
                        p.rect_filled(head, 0.0, color);
                        let label = format!("✋ {} {}  •  {:.1}s", tr("Clipe"), k + 1, (e - s) as f32 / self.rate.max(1) as f32);
                        p.with_clip_rect(head.intersect(r)).text(head.left_center() + vec2(8.0, 0.0),
                            Align2::LEFT_CENTER, label, FontId::proportional(11.0), Color32::WHITE);
                        p.rect_stroke(b, 0.0, Stroke::new(2.0_f32, color));
                        // barras grossas marcam o começo e o fim
                        for x in [b.left() + 2.0, b.right() - 2.0] {
                            p.vline(x, b.y_range(), Stroke::new(4.0_f32, color));
                        }
                        // linha de contraste no limite exato de cada clipe
                        for x in [b.left(), b.right()] {
                            p.vline(x, b.y_range(), Stroke::new(1.5_f32, ui.visuals().strong_text_color()));
                        }
                    }
                });
                let area = bar.union(row.response.rect).expand(4.0);
                let below = area.translate(vec2(0.0, 5.0));
                ui.painter().set(shadow, egui::Shape::rect_filled(below, 12.0, Color32::from_black_alpha(60)));
                ui.painter().set(card, egui::Shape::rect_filled(area, 12.0, ui.visuals().faint_bg_color));
                let stroke = if self.active != i { Stroke::new(1.0_f32, Color32::GRAY) }
                    else { Stroke::new(if self.track_selected { 3.0_f32 } else { 1.5_f32 }, accent()) };
                ui.painter().rect_stroke(area, 12.0, stroke);
                ui.add_space(18.0);
            }
            // arrasto de clipe, inclusive para outra faixa
            if let Some((src, k, grab)) = self.drag {
                let mouse = ui.input(|i| i.pointer.latest_pos());
                let clip = self.tracks.get(src).and_then(|t| t.clips.get(k)).copied();
                if let (Some(m), Some((a, b)), false) = (mouse, clip, lanes.is_empty()) {
                    let dst = lanes.iter().position(|r| m.y <= r.bottom() + 8.0).unwrap_or(lanes.len() - 1);
                    let r = lanes[dst];
                    let x = ((m.x - r.left()) / r.width()).clamp(0.0, 1.0);
                    let want = (view + (x * span as f32) as usize).saturating_sub(grab);
                    // encaixa o começo ou o fim do clipe, o que estiver mais perto
                    let (head, tail) = (self.snap(want), self.snap(want + b - a).saturating_sub(b - a));
                    let want = if tail != want && (head == want || tail.abs_diff(want) < head.abs_diff(want)) { tail } else { head };
                    let to = clips::free_pos(&self.tracks[dst].clips, b - a, want, (dst == src).then_some(k));
                    let to_x = |f: usize| r.left() + (f as f32 - view as f32) / span as f32 * r.width();
                    let ghost = Rect::from_min_max(pos2(to_x(to), r.top()), pos2(to_x(to + b - a), r.bottom()));
                    let color = ui.visuals().warn_fg_color;
                    ui.painter().rect_filled(ghost, 0.0, color.gamma_multiply(0.2));
                    ui.painter().rect_stroke(ghost, 0.0, Stroke::new(3.0_f32, color));
                    if ui.input(|i| i.pointer.any_released()) {
                        self.drag = None;
                        self.move_clip(src, k, dst, to);
                    }
                }
                if !ui.input(|i| i.pointer.any_down()) { self.drag = None; }
            }
            // soltar uma faixa sobre outra troca as duas de lugar
            if let Some(src) = self.track_drag {
                if let (Some(m), false) = (ui.input(|i| i.pointer.latest_pos()), lanes.is_empty()) {
                    let dst = lanes.iter().position(|r| m.y <= r.bottom() + 8.0).unwrap_or(lanes.len() - 1);
                    let color = ui.visuals().warn_fg_color;
                    ui.painter().rect_stroke(lanes[dst], 0.0, Stroke::new(4.0_f32, color));
                    if ui.input(|i| i.pointer.any_released()) && dst != src {
                        swap = Some((src, dst));
                    }
                }
                if !ui.input(|i| i.pointer.any_down()) { self.track_drag = None; }
            }
            if let Some(i) = remove_track {
                self.stop();
                self.snapshot();
                self.tracks.remove(i);
                self.active = 0;
            }
            if let Some((a, b)) = swap {
                if b < self.tracks.len() {
                    self.stop();
                    self.snapshot();
                    self.tracks.swap(a, b);
                    self.active = b;
                }
            }
        });
        // grade e cursor contínuos, da régua até a última faixa
        let x = |f: f32| top.left() + (f - view as f32) / span as f32 * top.width();
        let y = top.top()..=area.inner_rect.bottom();
        let p = ui.painter().with_clip_rect(Rect::from_x_y_ranges(top.x_range(), y.clone()));
        let mut t = (view as f32 / step).ceil() * step;
        while t <= (view + span) as f32 {
            p.vline(x(t), top.bottom()..=area.inner_rect.bottom(), Stroke::new(1.0_f32, ui.visuals().text_color().gamma_multiply(0.15)));
            t += step;
        }
        let color = if self.rec.is_some() { Color32::from_rgb(255, 85, 95) } else { ui.visuals().warn_fg_color };
        p.vline(x(head as f32), y, Stroke::new(2.0_f32, color));
        ui.horizontal(|ui| {
            ui.add_space(SIDE + ui.spacing().item_spacing.x);
            ui.spacing_mut().slider_width = width;
            ui.add(egui::Slider::new(&mut self.view, 0..=max_view).show_value(false));
        });
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.stop();
        self.autosave();
        self.save_config();
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.play.is_some() || self.rec.is_some() { ctx.request_repaint(); }
        if let Some((s, ..)) = &self.play { s.set_volume(self.out_vol * lin(self.master_db)); }
        self.shortcuts(ctx);
        self.tick(ctx);
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            self.menus(ui);
            if !self.hide_tools && !self.transport_bottom() {
                ui.separator();
                self.toolbar(ui);
            }
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            let r = self.rate.max(1) as f32;
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}: {} Hz", tr("Taxa"), self.rate));
                ui.separator();
                ui.label(tr("Posição"));
                ui.monospace(time(self.position().unwrap_or(self.sel.0) as f32 / r));
                ui.separator();
                ui.label(tr("Seleção"));
                ui.monospace(format!("{} – {}", time(self.sel.0 as f32 / r), time(self.sel.1 as f32 / r)));
            });
            ui.small(&self.status);
        });
        // no estilo Audition, o transporte fica embaixo
        if !self.hide_tools && self.transport_bottom() { egui::TopBottomPanel::bottom("transport").show(ctx, |ui| self.toolbar(ui)); }
        self.mixer(ctx);
        if !self.hide_master { egui::TopBottomPanel::bottom("master").show(ctx, |ui| self.master_view(ui)); }
        self.side_panel(ctx);
        egui::CentralPanel::default().show(ctx, |ui| self.timeline(ui));
        self.fx_window(ctx);
        self.welcome_window(ctx);
    }
}
