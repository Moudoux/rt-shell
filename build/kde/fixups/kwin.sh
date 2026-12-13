# KWin on grate (Tegra 3, GLES 2.0): local patch (uncommitted edits in sources/kwin, exported with git diff).
# Anchored after the tarball line (6.8.4 dropped Arch's c9d72079 patch and has no prepare(), so we add one).
cp /pkg/fixups/kwin-surface-rt-gles2.patch .
sed -i -e 's|^  https://download.kde.org/stable/plasma/$_dirver/$pkgname-$pkgver.tar.xz{,.sig}$|&\n  kwin-surface-rt-gles2.patch|' \
       -e "s/^pkgrel=\([0-9]*\)$/pkgrel=\1.${SRT_REL:-1}/" PKGBUILD
python3 -I - <<'PY'
import re
t=open('PKGBUILD').read()
assert 'kwin-surface-rt-gles2.patch' in t, 'source anchor not found'
m=re.search(r"^sha256sums=\((.*?)\)", t, re.S|re.M)
t=t[:m.end(1)]+"\n            'SKIP'"+t[m.end(1):]
if 'prepare() {' in t:
    t=t.replace("prepare() {", "prepare() {\n  patch -d $pkgname-$pkgver -p1 < kwin-surface-rt-gles2.patch",1)
else:
    assert t.count("build() {")==1
    t=t.replace("build() {", "prepare() {\n  patch -d $pkgname-$pkgver -p1 < kwin-surface-rt-gles2.patch\n}\n\nbuild() {",1)
open('PKGBUILD','w').write(t)
PY
grep -n -A3 '^source=\|^sha256sums=\|^prepare\|^pkgrel' PKGBUILD
