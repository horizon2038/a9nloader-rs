#!/bin/sh
set -eu

# Keep the supplied SVG unchanged. Trim its wide artboard and rasterize against
# the same background as the boot screen, retaining antialiased edges.
resource_dir="$(CDPATH= cd -- "$(dirname -- "$0")/../resources" && pwd)"
rsvg-convert --height 256 "$resource_dir/a9n-logo.svg" |
    magick - -trim +repage -background '#141414' -alpha remove -alpha off \
        -type TrueColor -depth 8 "BMP3:$resource_dir/a9n-logo.bmp"
