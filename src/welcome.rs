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
        self.recent.truncate(6);
        self.save_config();
    }

    pub fn open_output(&mut self) {
        if self.out.is_some() { return; }
        let chosen = self.output.as_ref().and_then(|n| cpal::default_host().output_devices().ok()?
            .find(|d| d.name().is_ok_and(|x| &x == n)));
        self.out = chosen.and_then(|d| OutputStream::try_from_device(&d).ok())
            .or_else(|| OutputStream::try_default().ok());
    }

    /// Tela inicial em três colunas: começar, recentes e configurações
    pub fn welcome_window(&mut self, ctx: &egui::Context) {
        use super::fx::txt;
        let (mut start, mut chosen, mut changed) = (false, None, false);
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| ui.heading(tr("Boas-vindas")));
            ui.add_space(30.0);
            ui.columns(3, |c| {
                c[0].heading(tr("Começar"));
                if c[0].button(txt("Projeto vazio / continuar", "Empty project / continue")).clicked() { start = true; }
                if c[0].button(tr("Importar WAV…")).clicked() { self.import(); start = true; }
                if c[0].button(txt("Abrir projeto…", "Open project…")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Silver4UD1O", &["s4ud"]).pick_file() {
                        chosen = Some(p);
                    }
                }
                let auto = project::autosave_path();
                if auto.exists() && c[0].button(txt("Recuperar salvamento automático", "Recover autosave")).clicked() {
                    chosen = Some(auto);
                }

                c[1].heading(tr("Arquivos recentes"));
                if self.recent.is_empty() { c[1].label(tr("Nenhum ainda")); }
                for p in &self.recent {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    if c[1].link(name.as_ref()).on_hover_text(p.display().to_string()).clicked() {
                        chosen = Some(p.clone());
                    }
                }

                let ui = &mut c[2];
                ui.heading(txt("Configurações", "Settings"));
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
                    ui::theme(ctx, self.light);
                    changed = true;
                }
                ui.label("Layout");
                ui.horizontal(|ui| {
                    for (n, name) in ["Audacity", "Audition", "FL Studio"].into_iter().enumerate() {
                        if ui.radio(ui::layout() == n, name).clicked() {
                            ui::set_layout(n);
                            ui::theme(ctx, self.light);
                            changed = true;
                        }
                    }
                });
                ui.label(tr("Microfone"));
                changed |= combo(ui, "w_mic", &self.mics, &mut self.mic);
                ui.label(tr("Saída de som"));
                if combo(ui, "w_out", &self.outs, &mut self.output) {
                    self.stop_play();
                    self.out = None;
                    changed = true;
                }
            });
        });
        if changed { self.save_config(); }
        if let Some(p) = chosen { self.import_path(p); start = true; }
        if start { self.welcome = false; }
    }
}
