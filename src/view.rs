//! Painéis: menu Exibir, restaurar e layout personalizado
use super::*;
use super::fx::txt;
use eframe::egui;

impl App {
    pub fn transport_bottom(&self) -> bool { (ui::layout() == 1) != self.dock_flip }

    /// Volta aos painéis padrão do layout atual
    pub fn reset_panels(&mut self) {
        (self.rack_flip, self.mixer_flip, self.dock_flip) = (false, false, false);
        (self.hide_tools, self.hide_master, self.mixer_float) = (false, false, false);
    }

    pub fn panel_bits(&self) -> [bool; 6] {
        [self.rack_flip, self.mixer_flip, self.dock_flip, self.hide_tools, self.hide_master, self.mixer_float]
    }

    pub fn set_panel_bits(&mut self, v: &[f32]) {
        if v.len() != 6 { return; }
        let b = |i: usize| v[i] > 0.0;
        (self.rack_flip, self.mixer_flip, self.dock_flip) = (b(0), b(1), b(2));
        (self.hide_tools, self.hide_master, self.mixer_float) = (b(3), b(4), b(5));
    }

    pub fn view_menu(&mut self, ui: &mut egui::Ui) {
        let l = ui::layout();
        let mut changed = false;
        let mut check = |ui: &mut egui::Ui, on: &mut bool, pt, en| {
            let hit = ui.checkbox(on, txt(pt, en)).changed();
            changed |= hit;
            hit
        };
        let mut rack = (l != 0) != self.rack_flip;
        if check(ui, &mut rack, "Arquivos e efeitos  (F6)", "Files and effects  (F6)") { self.rack_flip = rack != (l != 0); }
        let mut mixer = (l == 2) != self.mixer_flip;
        if check(ui, &mut mixer, "Mixer  (F9)", "Mixer  (F9)") { self.mixer_flip = mixer != (l == 2); }
        check(ui, &mut self.mixer_float, "Mixer em janela flutuante", "Floating mixer");
        let mut tools = !self.hide_tools;
        if check(ui, &mut tools, "Barra de ferramentas", "Toolbar") { self.hide_tools = !tools; }
        let mut bottom = self.transport_bottom();
        if check(ui, &mut bottom, "Barra de ferramentas embaixo", "Toolbar at the bottom") { self.dock_flip = bottom != (l == 1); }
        let mut master = !self.hide_master;
        if check(ui, &mut master, "Master", "Master") { self.hide_master = !master; }
        ui.separator();
        if ui.button(txt("Salvar como meu layout", "Save as my layout")).clicked() {
            let mut mine = vec![l as f32];
            mine.extend(self.panel_bits().map(|b| b as u8 as f32));
            self.my_layout = mine;
            changed = true;
            ui.close_menu();
        }
        if ui.add_enabled(self.my_layout.len() == 7, egui::Button::new(txt("Usar meu layout", "Use my layout"))).clicked() {
            let mine = self.my_layout.clone();
            ui::set_layout(mine[0] as usize);
            ui::theme(ui.ctx(), self.light);
            self.set_panel_bits(&mine[1..]);
            changed = true;
            ui.close_menu();
        }
        if ui.button(txt("Restaurar painéis", "Reset panels")).clicked() {
            self.reset_panels();
            changed = true;
            ui.close_menu();
        }
        if changed { self.save_config(); }
    }
}
