<p align="center">
  <img src="docs/assets/logo-512.png" alt="RustTube" width="120">
</p>

<h1 align="center">RustTube</h1>

<p align="center">
  A native YouTube client for macOS, Windows and Linux.<br>
  No browser. No ads. No tracking.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS-10.15%2B-111111?logo=apple&logoColor=white" alt="macOS 10.15+">
  <img src="https://img.shields.io/badge/arch-universal%20(x86__64%20%2B%20arm64)-444444" alt="Universal">
  <img src="https://img.shields.io/badge/built%20with-Rust-B7410E" alt="Rust">
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT">
</p>

<p align="center">
  <a href="https://out-dated.github.io/RustTube/">Project page</a> ·
  <a href="https://github.com/out-dated/RustTube/releases/latest">Downloads</a> ·
  <a href="https://github.com/amitskr/RustTube">Original project</a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="RustTube home feed" width="900">
</p>

## This build

This fork is packaged to run on **older macOS versions (macOS 10.15 Catalina and up)** as a **universal** app (Intel + Apple Silicon). It keeps the same RustTube experience — a fast, native desktop YouTube client with the GPU-drawn interface and libmpv playback — with a small performance pass on top.

**What's in the performance pass**
- **Zero-copy video frames** — mpv renders BGRA into 64-byte-aligned pooled buffers that go straight to the GPU atlas (no per-frame copy/alpha-fix allocation).
- **Lighter redraws** — decoded frames repaint only the video surface, not the whole player UI 30–60 times a second.
- **Hardware-aware codec choice** — when VP9 has no hardware decode but H.264 does (common on Intel Macs), H.264 is preferred at the same resolution.
- **Fewer UI stalls** — removed blocking mpv property reads from UI-thread paths.

## Features

- No ads, no tracking, no browser engine
- SponsorBlock, DeArrow, and Return YouTube Dislike built in
- Home, search, Shorts, subscriptions, channels, playlists, downloads
- libmpv player: hardware decode, 360p–4K, captions (styled), chapters, speed control, PiP/miniplayer, theater/fullscreen
- Tabs, queue/autoplay/loop, resume, watch history
- macOS, Windows, and Linux

## Downloads

| Platform | Build | Notes |
|---|---|---|
| **macOS 10.15+** | [`RustTube-macOS-10.15-universal.zip`](https://github.com/out-dated/RustTube/releases/latest) | Universal (x86_64 + arm64), compiled for this fork |
| **Windows** | [`RustTube-1.4.0-setup.exe`](https://github.com/out-dated/RustTube/releases/latest) / [`.zip`](https://github.com/out-dated/RustTube/releases/latest) | Windows builds sourced from the upstream v1.4.0 release (not compiled here) |
| **Android** | Source in [`Android/`](Android/) | No upstream release APK available to repackage; build from source |

> macOS note: RustTube uses libmpv. If playback needs it, install mpv (`brew install mpv`).

## Credits

RustTube is made by **[Avaneesh Inamdar](https://github.com/amitskr)** — original repository: **[amitskr/RustTube](https://github.com/amitskr/RustTube)** (MIT).  
This fork exists to keep it running smoothly on older macOS versions and to carry the performance pass above. All credit for RustTube goes to the original author.

<details>
<summary>Downgraded by Samar</summary>

with OpenCode

</details>

## License

[MIT](LICENSE) — same as the original project.
