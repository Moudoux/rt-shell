# Kirigami on grate: plain icon shader variant for icons at rest (no pow per
# pixel); local patch from sources/kirigami (git diff, uncommitted).
# (6.31.0 needed a sha256 override for a re-rolled tarball; 6.32.0 matches Arch's checksum, so it is gone.)
cp /pkg/fixups/kirigami-icon-plain.patch .
sed -i -e "s/^pkgrel=\([0-9]*\)$/pkgrel=\1.${SRT_REL:-1}/" \
       -e "s|^source=(\(.*\))$|source=(\1\n        kirigami-icon-plain.patch)|" PKGBUILD
python3 -I - <<'PY'
import re
t=open('PKGBUILD').read()
m=re.search(r"^sha256sums=\((.*?)\)", t, re.S|re.M)
t=t[:m.end(1)]+"\n            'SKIP'"+t[m.end(1):]
t=t.replace("build() {", "prepare() {\n  patch -d $pkgname-$pkgver -p1 < kirigami-icon-plain.patch\n}\n\nbuild() {",1)
open('PKGBUILD','w').write(t)
PY
grep -n -A3 '^source=\|^sha256sums=\|^prepare\|^pkgrel' PKGBUILD
