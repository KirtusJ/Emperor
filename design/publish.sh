#!/bin/sh
# Run from design/. ImageMagick 7.1.1-43 Q16.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for name in light dark mascot; do
  git show 2734ae2d2ebcf015e54b6c93853e59adbe38bc72:design/$name.png > "$tmp/$name.png"
done
# Leave space above the eye while keeping the bill legible at 64 px.
magick -size 512x512 xc:none \
  \( "$tmp/mascot.png" -resize '490x393!' \) -geometry +11+122 -composite \
  \( crown.png -resize 166 \) -geometry +116+10 -composite -strip PNG32:mascot.png
magick mascot.png -resize 64 -strip PNG32:icon.png
for theme in light dark; do
  # Restore the linear ground under the old bird. Leave every letter intact.
  magick "$tmp/$theme.png" \( +clone -crop 440x360+0+0 +repage \
    -fx 'u.p{0,j}+(u.p{439,j}-u.p{0,j})*i/439' \) -geometry +0+0 -composite \
    \( mascot.png -resize 304 \) -geometry +119+28 -composite -strip "PNG24:$theme.png"
done
sha256sum dark.png icon.png light.png mascot.png crown.png > SHA256SUMS
