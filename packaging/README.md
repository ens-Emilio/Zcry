# ZeroFlow Linux Packaging & Desktop Integration

This directory contains distribution packaging manifests and freedesktop / KDE
desktop integration templates for **ZeroFlow** (`com.github.keekyslusus.zeroflow`).

For Tauri's built-in `.deb` and `.AppImage` bundle targets, see
[../docs/PACKAGING.md](../docs/PACKAGING.md).

## Contents

- `flatpak/com.github.keekyslusus.zeroflow.yml` - Flatpak manifest with Wayland,
  fallback X11, PipeWire/PulseAudio, network, notification, tray, and
  `xdg-desktop-portal` (`ScreenCast`, `GlobalShortcuts`, `Screenshot`) permissions.
- `rpm/zeroflow.spec` - RPM spec targeting Fedora, RHEL/EPEL, and openSUSE.
- `linux/com.github.keekyslusus.zeroflow.desktop` - Application desktop entry
  supporting `image/png`, `image/jpeg`, and `image/webp` ("Open With") plus
  `capture`, `ocr`, and `music` desktop actions.
- `linux/zeroflow-dolphin.desktop` - KDE Dolphin context-menu integration
  (`Search Image`, `Extract Text (OCR)`, `Translate Image`).
- `linux/com.github.keekyslusus.zeroflow.service` - D-Bus session activation
  service template (`com.github.keekyslusus.zeroflow`).

## Flatpak

### Prerequisites

```sh
flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub \
  org.gnome.Platform//47 \
  org.gnome.Sdk//47 \
  org.freedesktop.Sdk.Extension.rust-stable//24.08 \
  org.freedesktop.Sdk.Extension.node20//24.08
```

### Build and install locally

Run from the repository root:

```sh
flatpak-builder --user --install --force-clean build-dir \
  packaging/flatpak/com.github.keekyslusus.zeroflow.yml
```

Run the installed Flatpak:

```sh
flatpak run com.github.keekyslusus.zeroflow
```

Notes for Flathub / offline builds:

- Replace the local `type: dir` source in the `zeroflow` module with a pinned
  archive/tag source plus generated `cargo-sources.json` (via
  `flatpak-cargo-generator`) and `node-sources.json` (via `flatpak-node-generator`).

## RPM (Fedora / RHEL / openSUSE)

### Install build dependencies

Fedora / RHEL:

```sh
sudo dnf install rpm-build rpmdevtools clang-devel desktop-file-utils nodejs pnpm \
  rust cargo 'pkgconfig(dbus-1)' 'pkgconfig(gtk+-3.0)' 'pkgconfig(lept)' \
  'pkgconfig(libpipewire-0.3)' 'pkgconfig(tesseract)' 'pkgconfig(webkit2gtk-4.1)'
```

openSUSE:

```sh
sudo zypper install rpm-build clang-devel desktop-file-utils nodejs20 nodejs-pnpm \
  rust cargo 'pkgconfig(dbus-1)' 'pkgconfig(gtk+-3.0)' 'pkgconfig(lept)' \
  'pkgconfig(libpipewire-0.3)' 'pkgconfig(tesseract)' 'pkgconfig(webkit2gtk-4.1)'
```

### Build RPM

```sh
rpmdev-setuptree
git archive --format=tar.gz --prefix=Zcry-0.1.1/ -o ~/rpmbuild/SOURCES/zeroflow-0.1.1.tar.gz HEAD
rpmbuild -ba packaging/rpm/zeroflow.spec
```

Install the resulting package:

```sh
sudo dnf install ~/rpmbuild/RPMS/$(uname -m)/zeroflow-0.1.1-*.rpm
# or on openSUSE:
sudo zypper install ~/rpmbuild/RPMS/$(uname -m)/zeroflow-0.1.1-*.rpm
```

## Manual Desktop Integration

If you install a locally built `zeroflow` binary (for example to `~/.local/bin/zeroflow`
or `/usr/local/bin/zeroflow`), install the desktop integration files for your user:

```sh
# 1. Application icon
install -Dm644 static/icons/icon.png \
  ~/.local/share/icons/hicolor/512x512/apps/com.github.keekyslusus.zeroflow.png

# 2. Desktop entry (adjust Exec= if zeroflow is not in $PATH)
install -Dm644 packaging/linux/com.github.keekyslusus.zeroflow.desktop \
  ~/.local/share/applications/com.github.keekyslusus.zeroflow.desktop

# 3. D-Bus session activation service (point Exec= to your binary path)
install -d ~/.local/share/dbus-1/services
sed "s|^Exec=.*|Exec=$HOME/.local/bin/zeroflow|" \
  packaging/linux/com.github.keekyslusus.zeroflow.service \
  > ~/.local/share/dbus-1/services/com.github.keekyslusus.zeroflow.service

# 4. KDE Dolphin service menu (Plasma 6 path; use ~/.local/share/kservices5/ServiceMenus/ on Plasma 5)
install -Dm755 packaging/linux/zeroflow-dolphin.desktop \
  ~/.local/share/kio/servicemenus/zeroflow-dolphin.desktop

# Refresh caches
update-desktop-database ~/.local/share/applications
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor
```

## Verification

Validate syntax and metadata before submitting or publishing packages:

```sh
# Desktop entry validation
desktop-file-validate packaging/linux/com.github.keekyslusus.zeroflow.desktop

# Flatpak manifest YAML & lint
python3 -c "import yaml; yaml.safe_load(open('packaging/flatpak/com.github.keekyslusus.zeroflow.yml'))"
flatpak-builder --show-manifest packaging/flatpak/com.github.keekyslusus.zeroflow.yml >/dev/null

# RPM spec syntax and lint (on RPM-based hosts)
rpmspec -P packaging/rpm/zeroflow.spec >/dev/null
rpmlint packaging/rpm/zeroflow.spec
```

Runtime notes:

- ZeroFlow forces `WEBKIT_DISABLE_DMABUF_RENDERER=1` in `src-tauri/src/main.rs`
  (and in the Flatpak environment) to avoid WebKitGTK Wayland compositing protocol
  errors on KWin/Wayland.
- Desktop entry and Dolphin actions pass `--capture`, `--ocr`, `--music`,
  `--translate`, and image file paths (`%F` / `%f`) to `zeroflow`.
