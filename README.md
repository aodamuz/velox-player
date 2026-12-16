# Velox Player (Windows 11 x64)

Ultra-fast, minimal native Windows 11 x64 audio & video player written in Rust.

## Key Capabilities

- **Zero FFmpeg overhead**: Uses Microsoft Media Foundation (`IMFMediaEngine` + `IMFDXGIDeviceManager`) with hardware DXVA2/D3D11VA decoding directly on the GPU.
- **Zero-copy GPU pipeline**: Decoded frames transfer directly into a Direct3D 11 `IDXGISwapChain1` backbuffer with Direct2D vector SVG-style icons.
- **Transparent 0 dB Smart Audio Compressor**: Custom broadband Media Foundation Transform (`IMFTransform`) that raises quiet audio/video to a consistent 0 dBFS ceiling without altering frequencies (zero EQ/bass/mid/treble coloration).
- **Persistent Volume & Left-Edge History Drawer**: Remembers your last volume/mute/compressor settings and recently played files in `%LOCALAPPDATA%\VeloxPlayer\state.dat`. Hovering the left edge opens the Recent Files drawer and auto-hides 500 ms after the pointer leaves.
- **Windows 11 Installer (`velox-player-setup.exe`)**: Registers `Capabilities`, `RegisteredApplications`, `SupportedTypes`, and `OpenWithProgids` for all major video & audio formats.

## Keyboard Shortcuts

| Key | Action |
| :--- | :--- |
| `Space` / `K` | Play / Pause |
| `Left` / `Right` | Seek -5s / +5s |
| `Ctrl + Left` / `Right` | Seek -10s / +10s |
| `Shift + Left` / `Right` | Seek -30s / +30s |
| `Ctrl + Shift + Left` / `Right` | Seek -60s / +60s |
| `J` / `L` | Seek -10s / +10s |
| `,` / `.` | Step Backward / Forward 1 Frame |
| `Up` / `Down` | Volume +5% / -5% |
| `M` | Mute / Unmute |
| `C` | Toggle Smart 0 dB Broadband Compressor |
| `H` | Toggle Recent Files History Drawer |
| `F` / `F11` / `Alt+Enter` | Toggle Fullscreen |
| `Esc` | Exit Fullscreen |
| `[` / `]` | Speed -0.25x / +0.25x |
| `Backspace` | Reset Speed to 1.0x |
| `N` / `PageDown` | Next File in Folder |
| `P` / `PageUp` | Previous File in Folder |
| `R` | Toggle Loop / Repeat |
| `T` | Toggle Always on Top |
| `O` / `Ctrl+O` | Open File Dialog |
| `0` – `9` | Jump to 0% – 90% |
| `Q` / `Ctrl+Q` | Quit |

## Build Locally (Windows 11 x64)

```powershell
cd rust-player
cargo build --release --target x86_64-pc-windows-msvc
```

To build the Windows 11 installer (`velox-player-setup.exe`) with Inno Setup 6:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" installer\velox-setup.iss
```
