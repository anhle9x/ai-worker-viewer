#!/bin/bash
# Make the AI Worker Viewer .deb from the Flutter Linux bundle, with no trace of the original name in what gets installed.
# It replaces build.py's build_flutter_deb for this fork, so build.py stays as upstream wrote it and still merges.
#
#   .github/ai-worker/linux/make-deb.sh <version> <deb arch: amd64|arm64> <bundle dir> <output .deb>
#
# Installs: /usr/share/aiworkerviewer (program, lib/libaiworkerviewer.so), /usr/bin/aiworkerviewer (made by postinst),
# the aiworkerviewer systemd service, the aiworkerviewer desktop files and icons. These names are the app name in
# lower case, which the Rust core uses for the service, the process and the settings folder (src/platform/linux.rs).
#
# Tạo gói .deb của AI Worker Viewer từ bundle Flutter Linux, không để tên gốc lọt vào những gì được cài.
# Script thay build_flutter_deb của build.py cho bản fork này, nên build.py giữ nguyên như bản gốc và vẫn ghép được.
# Cài: /usr/share/aiworkerviewer (chương trình, lib/libaiworkerviewer.so), /usr/bin/aiworkerviewer (postinst tạo),
# dịch vụ systemd aiworkerviewer, file desktop và biểu tượng aiworkerviewer. Các tên này là tên app viết thường,
# lõi Rust dùng nó cho dịch vụ, tiến trình và thư mục cấu hình (src/platform/linux.rs).
set -euo pipefail

VERSION="$1"
DEB_ARCH="$2"
BUNDLE="$3"
OUT="$4"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
NAME=aiworkerviewer

test -x "$BUNDLE/$NAME" || { echo "missing $BUNDLE/$NAME / thiếu $BUNDLE/$NAME"; exit 1; }
test -f "$BUNDLE/lib/lib$NAME.so" || { echo "missing $BUNDLE/lib/lib$NAME.so / thiếu $BUNDLE/lib/lib$NAME.so"; exit 1; }

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/usr/share/$NAME/files/systemd" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/icons/hicolor/scalable/apps" \
  "$STAGE/usr/share/applications" \
  "$STAGE/DEBIAN"
cp -r "$BUNDLE"/. "$STAGE/usr/share/$NAME/"
strip "$STAGE/usr/share/$NAME/lib/lib$NAME.so" || true
cp "$HERE/$NAME.service" "$STAGE/usr/share/$NAME/files/systemd/"
cp "$ROOT/res/128x128@2x.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/$NAME.png"
cp "$ROOT/res/scalable.svg" "$STAGE/usr/share/icons/hicolor/scalable/apps/$NAME.svg"
cp "$HERE/$NAME.desktop" "$HERE/$NAME-link.desktop" "$STAGE/usr/share/applications/"

# Same dependencies as build.py's generate_control_file. / Cùng các gói phụ thuộc như generate_control_file của build.py.
cat > "$STAGE/DEBIAN/control" <<EOF
Package: ai-worker-viewer
Section: net
Priority: optional
Version: $VERSION
Architecture: $DEB_ARCH
Maintainer: AI Worker <noreply@example.com>
Depends: libgtk-3-0t64 | libgtk-3-0, libxcb-randr0, libxdo3 | libxdo4, libxfixes3, libxcb-shape0, libxcb-xfixes0, libasound2t64 | libasound2, libsystemd0, curl, libva2, libva-drm2, libva-x11-2, libgstreamer-plugins-base1.0-0, gstreamer1.0-pipewire
Recommends: libayatana-appindicator3-1
Description: AI Worker Viewer
 Remote help for AI Worker: an administrator sees and controls this computer
 after the person at it accepts. A modified version of an open-source
 remote desktop program (AGPL-3.0).
EOF
cp "$HERE"/DEBIAN/postinst "$HERE"/DEBIAN/preinst "$HERE"/DEBIAN/prerm "$HERE"/DEBIAN/postrm "$STAGE/DEBIAN/"
chmod 755 "$STAGE"/DEBIAN/postinst "$STAGE"/DEBIAN/preinst "$STAGE"/DEBIAN/prerm "$STAGE"/DEBIAN/postrm
(cd "$STAGE" && find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
# Root owns every file, whoever runs the build. / Mọi file thuộc root, ai chạy bản dựng cũng vậy.
dpkg-deb --root-owner-group -Zxz -b "$STAGE" "$OUT"
dpkg-deb -I "$OUT"
