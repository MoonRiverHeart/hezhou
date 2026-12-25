Hezhou Editor — Debian package
==============================

Build prerequisites on Debian/Ubuntu:
- Rust toolchain
- Mono (`mono-devel` and `libmono-2.0-dev` for the compiler and native runtime)
- Vulkan/GLFW/X11 development packages for building the editor:
  `libasound2-dev libvulkan-dev libglfw3-dev libx11-dev libxrandr-dev libxi-dev libxcursor-dev libxinerama-dev pkg-config`
- python3

Build:

```bash
# from repository root
bash installer/linux/build_deb.sh
# or reuse release builds of both mono_editor_demo and hezhou-player
bash installer/linux/build_deb.sh --skip-build
```

Output: `dist/hezhou-editor_<version>_amd64.deb`

Install:

```bash
sudo apt install ./dist/hezhou-editor_1.2.1_amd64.deb
hezhou-editor
```

The package installs to `/opt/hezhou/editor`, adds `/usr/bin/hezhou-editor`
and a desktop entry. If Mono is available on the build host, `build_deb.py`
bundles `runtime/mono` (mono, mcs wrapper, 4.5 assemblies and native libmono
libraries) and removes Mono from the package dependencies. Vulkan/GLFW/X11
system libraries remain package dependencies because GPU drivers are host-specific.


The packaged Player starts its window without arguments and supports Mono scripts. When reusing binaries, build that executable from `engine/` with
`cargo build --release -p hezhou-player --bin hezhou-player --features standalone,mono-host`.
The editor, Player, fonts, templates, packages and plugins are staged together.
Run `python3 installer/linux/test_build_deb.py` from the repository root to
check a small archive and its file permissions with `dpkg-deb`.

The installed editor uses `$XDG_DATA_HOME/hezhou/editor` or
`$HOME/.local/share/hezhou/editor`. Each launch checks bundled files against
the last recorded versions. New files are added and unedited copies updated.
Edited and untracked files stay in place. When a legacy file has no baseline,
the local copy is kept. Copy failures leave the version marker unchanged and
the next launch retries.
