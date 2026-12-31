#!/bin/sh
# cria o atalho com ícone no menu de aplicativos (Linux)
cd "$(dirname "$0")" && cargo build --release || exit 1
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps
cp icons/app-icon.svg ~/.local/share/icons/hicolor/scalable/apps/silver4ud1o.svg
cat > ~/.local/share/applications/silver4ud1o.desktop <<FIM
[Desktop Entry]
Type=Application
Name=Silver4UD1O
Exec="$PWD/target/release/silver4ud1o"
Icon=silver4ud1o
StartupWMClass=silver4ud1o
Categories=AudioVideo;Audio;
FIM
