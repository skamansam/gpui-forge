#!/bin/sh
# Refresh the desktop, MIME and icon caches after install or removal.
# Each tool is optional — a minimal system still installs cleanly.
set -e
update-desktop-database -q 2>/dev/null || true
update-mime-database /usr/share/mime >/dev/null 2>&1 || true
gtk-update-icon-cache -q /usr/share/icons/hicolor 2>/dev/null || true
exit 0
