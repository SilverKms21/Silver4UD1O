//! Idiomas, preferências e janela de boas-vindas
use super::*;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static EN: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool { EN.load(Relaxed) }

pub fn tr(pt: &'static str) -> &'static str {
    if !EN.load(Relaxed) { return pt; }
    match pt {
        "Arquivo" => "File",
        "Importar WAV…" => "Import WAV…",
        "Exportar mixagem…" => "Export mix…",
        "Editar" => "Edit",
        "Desfazer  (Ctrl+Z)" => "Undo  (Ctrl+Z)",
        "Recortar" => "Cut",
        "Copiar" => "Copy",
        "Colar" => "Paste",
        "Apagar  (Delete)" => "Delete  (Del)",
        "Faixas" => "Tracks",
        "Remover faixa ativa" => "Remove active track",
        "Efeitos" => "Effects",
        "★ Dublagem (-23 LUFS)" => "★ Dubbing (-23 LUFS)",
        "★ Voz de rádio" => "★ Radio voice",
        "Redução de ruído (leve)" => "Noise reduction (light)",
        "Redução de ruído (forte)" => "Noise reduction (strong)",
        "Remover ronco" => "Remove rumble",
        "EQ: voz clara" => "EQ: clear voice",
        "EQ: voz quente" => "EQ: warm voice",
        "Compressor" => "Compressor",
        "Normalizar (-16 LUFS)" => "Normalize (-16 LUFS)",
        "Efeito telefone" => "Telephone effect",
        "Efeito sala (reverb)" => "Room reverb",
        "Silenciar" => "Silence",
        "Pausar" => "Pause",
        "Tocar (Espaço)" => "Play (Space)",
        "Parar" => "Stop",
        "Início" => "Start",
        "Fim" => "End",
        "Gravar" => "Record",
        "+ Faixa" => "+ Track",
        "✂ Dividir (S)" => "✂ Split (S)",
        "↺ Desfazer" => "↺ Undo",
        "Microfone" => "Microphone",
        "Padrão do sistema" => "System default",
        "ganho" => "gain",
        "volume de saída" => "output volume",
        "⏺ Gravando" => "⏺ Recording",
        "Ctrl + rolagem: zoom" => "Ctrl + scroll: zoom",
        "Saída" => "Output",
        "Mudo" => "Mute",
        "Estéreo" => "Stereo",
        "Subir faixa" => "Move track up",
        "Descer faixa" => "Move track down",
        "Selecionar clipe" => "Select clip",
        "Selecionar faixa inteira" => "Select whole track",
        "Separar aqui" => "Split here",
        "Juntar com o próximo" => "Join with next",
        "Juntar com o anterior" => "Join with previous",
        "Remover clipe" => "Remove clip",
        "Remover trecho selecionado" => "Remove selection",
        "Remover faixa" => "Remove track",
        "Posição" => "Position",
        "Seleção" => "Selection",
        "Grave (⏺) ou importe um WAV pelo menu Arquivo." => "Record (⏺) or import a WAV from the File menu.",
        "☀ Claro" => "☀ Light",
        "🌙 Escuro" => "🌙 Dark",
        "Clipe" => "Clip",
        "pico" => "peak",
        "Taxa" => "Rate",
        "Faixa" => "Track",
        "Gravação" => "Recording",
        "Boas-vindas" => "Welcome",
        "Idioma" => "Language",
        "Saída de som" => "Sound output",
        "Arquivos recentes" => "Recent files",
        "Nenhum ainda" => "None yet",
        "Começar" => "Get started",
        "Tema claro" => "Light theme",
        "Gravando... use fones para evitar retorno" => "Recording... use headphones to avoid feedback",
        "Erro na gravação" => "Recording error",
        "Erro ao abrir" => "Could not open",
        "Erro ao exportar" => "Export failed",
        "Exportado" => "Exported",
        "Trecho" => "Selection",
        "Use um WAV mono ou estéreo com áudio" => "Use a mono or stereo WAV with audio",
        "Não coube no cursor: o clipe foi para o espaço livre mais próximo" => "No room at the cursor: clip moved to the nearest free space",
        _ => pt,
    }
}

fn config() -> PathBuf {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    Path::new(&home).join(".silver4ud1o.conf")
}

fn combo(ui: &mut egui::Ui, id: &str, list: &[String], value: &mut Option<String>) -> bool {
    let before = value.clone();
    egui::ComboBox::from_id_source(id).width(260.0)
        .selected_text(value.clone().unwrap_or_else(|| tr("Padrão do sistema").into()))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, tr("Padrão do sistema"));
            for n in list { ui.selectable_value(value, Some(n.clone()), n); }
        });
    *value != before
}

impl App {
    pub fn load_config(&mut self) {
        self.welcome = true;
        self.outs = cpal::default_host().output_devices()
            .map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
        for line in std::fs::read_to_string(config()).unwrap_or_default().lines() {
            match line.split_once('=') {
                Some(("lang", v)) => EN.store(v == "en", Relaxed),
                Some(("light", v)) => self.light = v == "true",
                Some(("mic", v)) => self.mic = Some(v.into()),
                Some(("out", v)) => self.output = Some(v.into()),
                Some(("recent", v)) => self.recent.push(v.into()),
                _ => self.load_ui_line(line),
            }
        }
    }

    pub fn save_config(&self) {
        let lang = if EN.load(Relaxed) { "en" } else { "pt" };
        let mut s = format!("lang={lang}\nlight={}\n", self.light);
        if let Some(m) = &self.mic { s += &format!("mic={m}\n"); }
        if let Some(o) = &self.output { s += &format!("out={o}\n"); }
        for p in &self.recent { s += &format!("recent={}\n", p.display()); }
        s += &self.ui_state();
        let _ = std::fs::write(config(), s); // sem permissão: só não lembra
    }

    pub fn remember(&mut self, p: &Path) {
        self.recent.retain(|r| r != p);
        self.recent.insert(0, p.to_path_buf());
        self.recent.truncate(12);
        self.save_config();
    }

    pub fn open_output(&mut self) {
        if self.out.is_some() { return; }
        let chosen = self.output.as_ref().and_then(|n| cpal::default_host().output_devices().ok()?
            .find(|d| d.name().is_ok_and(|x| &x == n)));
        self.out = chosen.and_then(|d| OutputStream::try_from_device(&d).ok())
            .or_else(|| OutputStream::try_default().ok());
    }

    /// Janela flutuante de boas-vindas, aberta junto com o programa
    pub fn welcome_window(&mut self, ctx: &egui::Context) {
        use super::fx::txt;
        if !self.welcome { return; }
        let (mut open, mut start, mut chosen, mut changed) = (true, false, None::<PathBuf>, false);
        egui::Window::new(tr("Boas-vindas")).id(egui::Id::new("welcome")).open(&mut open)
            .collapsible(false).resizable(false)
            .default_pos(ctx.screen_rect().center() - egui::vec2(390.0, 270.0))
            .show(ctx, |ui| {
                ui.set_width(760.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(170.0);
                        ui.add(egui::Image::new(egui::include_image!("../icons/app-icon.svg")).fit_to_exact_size(egui::vec2(128.0, 128.0)));
                        if ui.selectable_label(!self.home.settings && self.home.kind == 0, txt("Início", "Home")).clicked() {
                            (self.home.settings, self.home.kind) = (false, 0);
                        }
                        for (kind, name) in [(1, txt("Projetos", "Projects")), (2, txt("Áudios", "Audio files"))] {
                            if ui.selectable_label(!self.home.settings && self.home.kind == kind, name).clicked() {
                                (self.home.settings, self.home.kind) = (false, kind);
                            }
                        }
                        if ui.selectable_label(self.home.settings, txt("Configurações", "Settings")).clicked() {
                            self.home.settings = true;
                        }
                        ui.add_space(20.0);
                        if ui.button(txt("Criar", "Create")).clicked() { self.new_open = true; start = true; }
                        if ui.button(txt("Abrir", "Open")).clicked() {
                            chosen = rfd::FileDialog::new().add_filter("Silver4UD1O / WAV", &["s4ud", "wav", "mp3", "flac", "ogg", "m4a"]).pick_file();
                        }
                        let auto = project::autosave_path();
                        if auto.exists() && ui.link(txt("Recuperar salvamento", "Recover autosave")).clicked() {
                            chosen = Some(auto);
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(560.0);
                        egui::ScrollArea::vertical().max_height(440.0).min_scrolled_height(440.0).show(ui, |ui| {
                            if self.home.settings {
                                changed |= self.home_settings(ui);
                            } else {
                                if self.home.kind == 0 { self.home_news(ui, &mut start); }
                                self.home_recent(ui, &mut chosen);
                            }
                        });
                    });
                });
            });
        if changed { self.save_config(); }
        if let Some(p) = chosen { self.import_path(p); start = true; }
        self.welcome = open && !start;
    }

    fn home_news(&mut self, ui: &mut egui::Ui, start: &mut bool) {
        use super::fx::txt;
        ui.horizontal(|ui| {
            ui.strong(txt("Desenvolva suas habilidades", "Build your skills"));
            let label = if self.home.hide_news { txt("Mostrar sugestões", "Show tips") } else { txt("Ocultar sugestões", "Hide tips") };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(label).clicked() { self.home.hide_news = !self.home.hide_news; }
            });
        });
        ui.separator();
        if self.home.hide_news { return; }
        egui::Frame::none().fill(ui.visuals().faint_bg_color).show(ui, |ui| {
            ui.horizontal(|ui| {
                // ilustração: uma forma de onda
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width() * 0.4, 170.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 0.0, egui::Color32::from_rgb(35, 50, 100));
                for i in 0..48 {
                    let h = 8.0 + 60.0 * ((i as f32 * 0.45).sin() * (i as f32 * 0.13).cos()).abs();
                    let x = r.left() + (i as f32 + 0.5) * r.width() / 48.0;
                    ui.painter().vline(x, r.center().y - h..=r.center().y + h,
                        egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(120, 180, 255)));
                }
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.add_space(30.0);
                    ui.heading(txt("Novidades: atalhos de teclado", "New: keyboard shortcuts"));
                    ui.label(txt("Edite mais rápido sem tirar as mãos do teclado.", "Edit faster without leaving the keyboard."));
                    ui.add_space(14.0);
                    if ui.add(egui::Button::new(txt("Ver atalhos", "See shortcuts")).rounding(18.0)).clicked() {
                        self.help = true;
                        *start = true;
                    }
                });
            });
        });
        ui.add_space(18.0);
    }

    fn home_recent(&mut self, ui: &mut egui::Ui, chosen: &mut Option<PathBuf>) {
        use super::fx::txt;
        ui.heading(txt("Recente", "Recent"));
        ui.horizontal(|ui| {
            ui.label(txt("Organizar", "Sort"));
            ui.selectable_value(&mut self.home.by_name, false, txt("Recente", "Recent"));
            ui.selectable_value(&mut self.home.by_name, true, txt("Nome", "Name"));
            ui.separator();
            ui.selectable_value(&mut self.home.list, false, txt("Grade", "Grid"));
            ui.selectable_value(&mut self.home.list, true, txt("Lista", "List"));
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.home.filter)
                .hint_text(txt("Filtrar arquivos recentes", "Filter recent files")).desired_width(200.0));
        });
        ui.add_space(10.0);
        let name = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let filter = self.home.filter.to_lowercase();
        let kind = self.home.kind;
        let mut files: Vec<PathBuf> = self.recent.iter().filter(|p| {
            let project = p.extension().is_some_and(|e| e == "s4ud");
            (kind == 0 || (kind == 1) == project) && name(p).to_lowercase().contains(&filter)
        }).cloned().collect();
        if self.home.by_name { files.sort_by_key(|p| name(p).to_lowercase()); }
        if files.is_empty() { ui.label(tr("Nenhum ainda")); return; }

        if self.home.list {
            for p in files {
                if ui.link(name(&p)).on_hover_text(p.display().to_string()).clicked() { *chosen = Some(p); }
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for p in files {
                // a miniatura da forma de onda é calculada uma vez só
                let peaks = self.home.thumbs.entry(p.clone()).or_insert_with(|| {
                    if p.extension().is_some_and(|e| e == "s4ud") { return Vec::new(); }
                    let Ok(a) = Audio::load(&p) else { return Vec::new() };
                    let per = (a.data.len() / 60).max(1);
                    a.data.chunks(per).map(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs())).min(1.0)).collect()
                });
                let (r, resp) = ui.allocate_exact_size(egui::vec2(170.0, 150.0), egui::Sense::click());
                let fill = if resp.hovered() { ui.visuals().widgets.hovered.bg_fill } else { ui.visuals().faint_bg_color };
                ui.painter().rect_filled(r, 4.0, fill);
                let mid = r.top() + 60.0;
                for (i, v) in peaks.iter().take(60).enumerate() {
                    let x = r.left() + 14.0 + i as f32 * 2.4;
                    ui.painter().vline(x, mid - v * 40.0..=mid + v * 40.0,
                        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(110, 160, 255)));
                }
                if peaks.is_empty() {
                    ui.painter().text(egui::pos2(r.center().x, mid), egui::Align2::CENTER_CENTER,
                        txt("PROJETO", "PROJECT"), egui::FontId::proportional(18.0), ui.visuals().text_color());
                }
                let short: String = name(&p).chars().take(22).collect();
                ui.painter().text(egui::pos2(r.center().x, r.bottom() - 18.0), egui::Align2::CENTER_CENTER,
                    short, egui::FontId::proportional(13.0), ui.visuals().strong_text_color());
                if resp.on_hover_text(p.display().to_string()).clicked() { *chosen = Some(p); }
            }
        });
    }

    fn home_settings(&mut self, ui: &mut egui::Ui) -> bool {
        use super::fx::txt;
        let mut changed = false;
        ui.heading(txt("Configurações", "Settings"));
        ui.separator();
        ui.label(tr("Idioma"));
        ui.horizontal(|ui| {
            for (name, en) in [("Português", false), ("English", true)] {
                if ui.radio(EN.load(Relaxed) == en, name).clicked() {
                    EN.store(en, Relaxed);
                    changed = true;
                }
            }
        });
        if ui.checkbox(&mut self.light, tr("Tema claro")).changed() {
            ui::theme(ui.ctx(), self.light);
            changed = true;
        }
        ui.label(tr("Microfone"));
        changed |= combo(ui, "w_mic", &self.mics, &mut self.mic);
        ui.label(tr("Saída de som"));
        if combo(ui, "w_out", &self.outs, &mut self.output) {
            self.stop_play();
            self.out = None;
            changed = true;
        }
        changed
    }
}

#[derive(Default)]
pub struct Home {
    settings: bool,
    by_name: bool,
    list: bool,
    hide_news: bool,
    kind: u8, // 0 tudo, 1 projetos, 2 áudios
    filter: String,
    thumbs: std::collections::HashMap<PathBuf, Vec<f32>>,
}
