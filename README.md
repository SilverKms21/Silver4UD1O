# Silver4UD1O

**English** | [Português](README.pt-BR.md)

Audio recorder and editor written in Rust, built for YouTube voice-overs and dubbing.

## Features
- Microphone recording with live waveform, while the other tracks play as a guide
- Multiple tracks with volume, pan, mute and solo
- Movable clips: split, join, remove, drag in time and between tracks
- Timeline with zoom and playhead, plus a master view (LUFS and peak)
- Presets: YouTube, Podcast, Dubbing and Radio voice
- Effects: noise reduction, rumble filter, equalizer, de-esser, compressor, normalize, gain, telephone, reverb, fades, silence
- Portuguese and English, light and dark themes, welcome window with recent files

## Install (Ubuntu/Debian)
```bash
sudo apt install curl build-essential pkg-config libasound2-dev libgtk-3-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
cargo run --release
```
Run the last command inside the project folder. Windows and macOS have not been tested.

## Quick start
1. Choose language, microphone and output in the welcome window.
2. Press **⏺** to record, or import a WAV (**File > Import WAV**).
3. Drag on the waveform to select. Drag a clip's ✋ bar to move it.
4. Right-click a track for select, split, join and remove.
5. Open **Effects**, adjust the sliders and apply.
6. **File > Export mix** saves a 24-bit stereo WAV.

## Controls
| Action | Control |
|---|---|
| Play / stop | Space |
| Split at cursor | S |
| Delete selection (closes the gap) | Delete |
| Undo (10 steps) | Ctrl+Z |
| Zoom | Ctrl + scroll |
| Swap tracks | Drag the track header |

## Video audio (FFmpeg)
```bash
ffmpeg -i video.mp4 -vn -ac 2 -ar 48000 audio.wav
ffmpeg -i video.mp4 -i mix.wav -map 0:v -map 1:a -c:v copy -c:a aac -b:a 192k final.mp4
```

## Projects and layouts
Projects are saved as `.s4ud`. Autosave runs every 5 minutes.

## Limitations
- Autosave keeps a single recovery file (`~/.silver4ud1o_autosave.s4ud`); save your project with Ctrl+S.
- WAV only (mono or stereo).
- No recording latency compensation.
- The limiter measures sample peak, not true peak.
- Long files may freeze the window while processing.
- Delivery specs vary between dubbing studios; confirm them with the client.

Settings are stored in `~/.silver4ud1o.conf`.

## Source layout
| File | Contents |
|---|---|
| `main.rs` | State, recording, playback, editing |
| `ui.rs` | Interface and timeline |
| `clips.rs` | Clip operations |
| `dsp.rs` | Audio processing |
| `fx.rs` | Effect and preset windows |
| `welcome.rs` | Languages, settings, welcome window |

## Icons
Original icons drawn for this project, in `icons/`.

## More shortcuts
Press **F1** inside the program for the full list.

## Panels
Use **View** to show or hide panels, float the mixer and save your own layout.

## Formats
MP3, FLAC, OGG and M4A need FFmpeg (`sudo apt install ffmpeg`). Choose the format in **File > New project**.

## Docking
Drag a panel by its title to a screen edge to dock it, or away to float it.
