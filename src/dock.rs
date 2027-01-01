//! Painéis flutuantes e acopláveis
use super::*;
use super::fx::txt;
use eframe::egui::{self, pos2, Sense};

// ferramentas, arquivos, mixer, master, efeitos
const DEFAULT: [u8; 5] = [0, 2, 1, 1, 4]; // 0 topo, 1 baixo, 2 esquerda, 3 direita, 4 flutuante
const WIDTH: [f32; 5] = [560.0, 220.0, 420.0, 720.0, 660.0];

/// Borda da tela sob o ponteiro, ou flutuante
fn zone(ctx: &egui::Context) -> u8 {
    let r = ctx.screen_rect();
    let Some(p) = ctx.input(|i| i.pointer.latest_pos()) else { return 4 };
    if p.x < r.left() + 60.0 { 2 } else if p.x > r.right() - 60.0 { 3 }
    else if p.y < r.top() + 70.0 { 0 } else if p.y > r.bottom() - 60.0 { 1 } else { 4 }
}

impl App {
    fn place(&self, id: usize) -> u8 { self.places.get(id).copied().unwrap_or(DEFAULT[id]).min(4) }

    fn set_place(&mut self, id: usize, place: u8) {
        if self.places.len() != 5 { self.places = DEFAULT.to_vec(); }
        self.places[id] = place;
        self.save_config();
    }

    fn visible(&self, id: usize) -> bool {
        match id {
            0 => !self.hide_tools,
            1 => (ui::layout() != 0) != self.rack_flip,
            2 => (ui::layout() == 2) != self.mixer_flip,
            3 => !self.hide_master,
            _ => self.fx_open.is_some(),
        }
    }

    fn close(&mut self, id: usize) {
        match id {
            0 => self.hide_tools = true,
            1 => self.rack_flip = !self.rack_flip,
            2 => self.mixer_flip = !self.mixer_flip,
            3 => self.hide_master = true,
            _ => self.fx_open = None,
        }
        self.save_config();
    }

    /// Cabeçalho (arraste para mover) e conteúdo de um painel
    fn panel_body(&mut self, ui: &mut egui::Ui, id: usize, title: &str) {
        ui.horizontal(|ui| {
            let sense = if self.place(id) == 4 { Sense::hover() } else { Sense::drag() };
            let text = egui::RichText::new(format!("∷ {title}")).strong();
            let grip = ui.add(egui::Label::new(text).selectable(false).sense(sense));
            if self.place(id) != 4 && grip.drag_stopped() {
                let to = zone(ui.ctx());
                self.set_place(id, to);
            }
            grip.on_hover_cursor(egui::CursorIcon::Grab);
            ui.menu_button("📌", |ui| {
                let names = [txt("Em cima", "Top"), txt("Embaixo", "Bottom"), txt("À esquerda", "Left"),
                    txt("À direita", "Right"), txt("Flutuante", "Floating")];
                for (p, name) in names.into_iter().enumerate() {
                    if ui.radio(self.place(id) == p as u8, name).clicked() {
                        self.set_place(id, p as u8);
                        ui.close_menu();
                    }
                }
            });
            if ui.small_button("✕").clicked() { self.close(id); }
        });
        match id {
            0 => self.toolbar(ui),
            1 => self.rack_body(ui),
            2 => self.mixer_body(ui),
            3 => self.master_view(ui),
            _ => self.fx_body(ui),
        }
    }

    pub fn docks(&mut self, ctx: &egui::Context) {
        let titles = [txt("Ferramentas", "Tools"), txt("Arquivos e efeitos", "Files and effects"),
            "Mixer", "Master", txt("Efeitos", "Effects")];
        for (id, title) in titles.into_iter().enumerate() {
            if !self.visible(id) { continue; }
            let (key, width) = (egui::Id::new(("dock", id)), WIDTH[id]);
            match self.place(id) {
                p @ (0 | 1) => {
                    let panel = if p == 0 { egui::TopBottomPanel::top(key) } else { egui::TopBottomPanel::bottom(key) };
                    panel.show(ctx, |ui| self.panel_body(ui, id, title));
                }
                p @ (2 | 3) => {
                    let panel = if p == 2 { egui::SidePanel::left(key) } else { egui::SidePanel::right(key) };
                    panel.default_width(width.min(300.0)).width_range(180.0..=520.0).show(ctx, |ui| {
                        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                            // largura definida evita que o painel cresça sozinho
                            ui.set_width(if id == 0 { 260.0 } else { width });
                            self.panel_body(ui, id, title);
                        });
                    });
                }
                _ => {
                    let shown = egui::Window::new(title).id(key).title_bar(false).resizable(false)
                        .default_pos(pos2(160.0 + 30.0 * id as f32, 120.0 + 30.0 * id as f32))
                        .show(ctx, |ui| {
                            ui.set_width(width);
                            self.panel_body(ui, id, title);
                        });
                    // soltar a janela numa borda acopla o painel
                    if shown.is_some_and(|w| w.response.drag_stopped()) {
                        let to = zone(ctx);
                        if to != 4 { self.set_place(id, to); }
                    }
                }
            }
        }
    }
}
