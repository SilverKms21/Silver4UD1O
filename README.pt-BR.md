# Silver4UD1O

[English](README.md) | **Português**

Gravador e editor de áudio em Rust, feito para narração de vídeos do YouTube e dublagem.

## Recursos
- Gravação pelo microfone com forma de onda ao vivo, tocando as outras faixas como guia
- Várias faixas com volume, panorama, mudo e solo
- Clipes móveis: separar, juntar, remover, arrastar no tempo e entre faixas
- Timeline com zoom e cursor, além da área master (LUFS e pico)
- Presets: YouTube, Podcast, Dublagem e Voz de rádio
- Efeitos: redução de ruído, filtro de ronco, equalizador, de-esser, compressor, normalizar, ganho, telefone, reverb, fades, silenciar
- Português e inglês, tema claro e escuro, janela de boas-vindas com arquivos recentes

## Instalação (Ubuntu/Debian)
```bash
sudo apt install curl build-essential pkg-config libasound2-dev libgtk-3-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
cargo run --release
```
Rode o último comando dentro da pasta do projeto. Windows e macOS não foram testados.

## Primeiros passos
1. Escolha idioma, microfone e saída na janela de boas-vindas.
2. Aperte **⏺** para gravar ou importe um WAV (**Arquivo > Importar WAV**).
3. Arraste sobre a forma de onda para selecionar. Arraste a barra ✋ para mover um clipe.
4. Clique com o botão direito na faixa para selecionar, separar, juntar e remover.
5. Abra **Efeitos**, ajuste os controles e aplique.
6. **Arquivo > Exportar mixagem** salva um WAV estéreo de 24 bits.

## Controles
| Ação | Controle |
|---|---|
| Tocar / parar | Espaço |
| Separar no cursor | S |
| Apagar seleção (fecha o espaço) | Delete |
| Desfazer (10 passos) | Ctrl+Z |
| Zoom | Ctrl + rolagem |
| Trocar faixas de lugar | Arrastar o cabeçalho da faixa |

## Áudio de vídeos (FFmpeg)
```bash
ffmpeg -i video.mp4 -vn -ac 2 -ar 48000 audio.wav
ffmpeg -i video.mp4 -i mixagem.wav -map 0:v -map 1:a -c:v copy -c:a aac -b:a 192k final.mp4
```

## Projetos e layouts
Os projetos são salvos em `.s4ud`. O salvamento automático roda a cada 5 minutos.

## Limitações
- O salvamento automático mantém um único arquivo de recuperação (`~/.silver4ud1o_autosave.s4ud`); salve seu projeto com Ctrl+S.
- Só WAV (mono ou estéreo).
- Não há compensação de latência na gravação.
- O limitador mede pico de amostra, não *true peak*.
- Arquivos longos podem travar a janela durante o processamento.
- Cada estúdio de dublagem tem sua especificação de entrega; confirme com o cliente.

As preferências ficam em `~/.silver4ud1o.conf`.

## Organização do código
| Arquivo | Conteúdo |
|---|---|
| `main.rs` | Estado, gravação, reprodução e edição |
| `ui.rs` | Interface e timeline |
| `clips.rs` | Operações com clipes |
| `dsp.rs` | Processamento de áudio |
| `fx.rs` | Janelas de efeitos e presets |
| `welcome.rs` | Idiomas, preferências e boas-vindas |

## Ícones
Ícones originais desenhados para este projeto, em `icons/`.

## Mais atalhos
Aperte **F1** no programa para ver a lista completa.

## Painéis
Use **Exibir** para mostrar ou ocultar painéis, soltar o mixer e salvar seu layout.

## Formatos
MP3, FLAC, OGG e M4A precisam do FFmpeg (`sudo apt install ffmpeg`). Escolha o formato em **Arquivo > Novo projeto**.

## Acoplar painéis
Arraste um painel pelo título até uma borda para acoplar, ou para o meio para soltar.
