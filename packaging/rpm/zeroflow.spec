Name:           zeroflow
Version:        0.1.2
Release:        1%{?dist}
Summary:        Circle to Search for Linux - screen capture, OCR, QR, and music recognition

License:        GPL-3.0-or-later
URL:            https://github.com/ens-Emilio/Zcry
Source0:        %{url}/archive/v%{version}/%{name}-%{version}.tar.gz

ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo
BuildRequires:  clang-devel
BuildRequires:  desktop-file-utils
BuildRequires:  nodejs >= 20
BuildRequires:  pkgconfig(dbus-1)
BuildRequires:  pkgconfig(gtk+-3.0)
BuildRequires:  pkgconfig(lept)
BuildRequires:  pkgconfig(libpipewire-0.3)
BuildRequires:  pkgconfig(tesseract)
BuildRequires:  pkgconfig(webkit2gtk-4.1)
BuildRequires:  rust >= 1.77

%if 0%{?fedora} || 0%{?rhel}
BuildRequires:  pnpm
Requires:       pipewire-utils
Requires:       tesseract-langpack-eng
%endif

%if 0%{?suse_version}
BuildRequires:  nodejs-pnpm
Requires:       pipewire-tools
Requires:       tesseract-ocr-traineddata-english
%endif

Requires:       hicolor-icon-theme
Requires:       xdg-desktop-portal
Recommends:     libnotify
Recommends:     tesseract

%description
ZeroFlow (Zcry) brings Circle to Search to the Linux desktop. Press a global
shortcut, circle or select any region of the screen, and search with Google
Lens, Yandex Images, Pinterest, or trace.moe. Includes offline Tesseract OCR,
QR code scanning, image/text translation, and PipeWire Shazam recognition.

%prep
%autosetup -n Zcry-%{version}

%build
export CARGO_NET_OFFLINE=true
pnpm install --frozen-lockfile
pnpm build
cargo build --release --manifest-path src-tauri/Cargo.toml

%install
install -Dm755 src-tauri/target/release/zeroflow %{buildroot}%{_bindir}/zeroflow

install -Dm644 static/icons/icon.png \
    %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/com.github.keekyslusus.zeroflow.png

install -Dm644 packaging/linux/com.github.keekyslusus.zeroflow.desktop \
    %{buildroot}%{_datadir}/applications/com.github.keekyslusus.zeroflow.desktop

install -Dm644 packaging/linux/zeroflow-dolphin.desktop \
    %{buildroot}%{_datadir}/kio/servicemenus/zeroflow-dolphin.desktop

install -d %{buildroot}%{_datadir}/dbus-1/services
sed 's|^Exec=.*|Exec=%{_bindir}/zeroflow|' \
    packaging/linux/com.github.keekyslusus.zeroflow.service \
    > %{buildroot}%{_datadir}/dbus-1/services/com.github.keekyslusus.zeroflow.service

install -d %{buildroot}%{_datadir}/zeroflow/sounds
install -m644 static/sounds/*.wav %{buildroot}%{_datadir}/zeroflow/sounds/

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/com.github.keekyslusus.zeroflow.desktop

%files
%license LICENSE
%doc README.md THIRD_PARTY_NOTICES.txt
%{_bindir}/zeroflow
%{_datadir}/applications/com.github.keekyslusus.zeroflow.desktop
%{_datadir}/dbus-1/services/com.github.keekyslusus.zeroflow.service
%dir %{_datadir}/kio
%dir %{_datadir}/kio/servicemenus
%{_datadir}/kio/servicemenus/zeroflow-dolphin.desktop
%{_datadir}/icons/hicolor/512x512/apps/com.github.keekyslusus.zeroflow.png
%dir %{_datadir}/zeroflow
%dir %{_datadir}/zeroflow/sounds
%{_datadir}/zeroflow/sounds/*.wav

%changelog
* Mon Dec 14 2026 ZeroFlow Contributors <maintainers@zeroflow.local> - 0.1.2-1
- Release 0.1.2: full 100-item roadmap, native WebP, session D-Bus service, local library, and Vitest suite
* Mon Dec 14 2026 ZeroFlow Contributors <maintainers@zeroflow.local> - 0.1.1-1
- Initial RPM package for ZeroFlow 0.1.1
