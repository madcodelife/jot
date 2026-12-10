#!/bin/sh
# Renders the site's link preview, design/og/og.png (1200×630 at 2x), from design/og/og.html with headless Chrome.
# Run it again after design/screenshots/light.png or the headline changes; scripts/build-site.sh copies the result.
#
#   scripts/og.sh
set -eu
cd "$(dirname "$0")/.."
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
"$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 --window-size=1200,630 \
  --screenshot="$PWD/design/og/og.png" "file://$PWD/design/og/og.html" 2>/dev/null
echo "design/og/og.png"
