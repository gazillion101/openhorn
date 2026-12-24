#!/usr/bin/env bash
# OpenHorn's installer for macOS: one package with two parts the Installer lets the user choose from (both chosen to
# begin with): the application, into /Applications, and the plug-in (Audio Unit, VST3, CLAP), into
# /Library/Audio/Plug-Ins. For every user of the Mac; the Installer asks for an administrator's password.
# Built on Linux, from an app and bundles that are already signed and notarized; the package is signed afterwards
# (a Developer ID Installer certificate) and notarized.
# usage: macos_pkg.sh FOLDER VERSION OUT.pkg
#   FOLDER holds OpenHorn.component, OpenHorn.vst3 and OpenHorn.clap, and OpenHorn.app (without it: the plug-in alone)
# needs: mkbom (bomutils), cksum, python3. MKBOM names another mkbom: the one of nixpkgs (0.2) aborts on any input
# ("buffer overflow detected") unless it is built with hardeningDisable = [ "fortify" "fortify3" ].
set -euo pipefail
src=${1:?the folder with the app and the bundles}; version=${2:?the version}; out=${3:?the package to write}
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
mkdir -p "$work/flat"
choices=""; lines=""

# part NAME ID TITLE DESCRIPTION WHERE TOP: the files under $work/NAME.root, installed under WHERE, become the
# component package NAME.pkg. TOP is "mode uid gid" of WHERE itself as macOS has it (/Applications: 775 root admin):
# the package names that folder too, and must not say anything else about it than what is already true.
part() {
  local name=$1 id=$2 title=$3 desc=$4 where=$5 top=$6 root="$work/$1.root" pkg="$work/flat/$1.pkg"
  mkdir -p "$pkg"
  chmod -R u+rwX,go+rX,go-w "$root"
  local files kb
  files=$(find "$root" | wc -l); kb=$(du -sk "$root" | cut -f1)
  # the payload (cpio, gzip) and the list the bill of materials is made from, both from one walk: everything belongs
  # to root:wheel, as Apple's own packages install, except the top folder
  python3 - "$root" "$pkg/Payload" "$work/$name.list" $top <<'PY'
import gzip, os, stat, subprocess, sys
root, payload, listing, tmode, tuid, tgid = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4], 8), int(sys.argv[5]), int(sys.argv[6])
names = ['.']
for d, ds, fs in os.walk(root):
    ds.sort()
    for n in sorted(ds + fs): names.append('./' + os.path.relpath(os.path.join(d, n), root))
names = ['.'] + sorted(names[1:])
out, lines, ino = bytearray(), [], 0
for n in names:
    p = os.path.join(root, n); st = os.lstat(p); ino += 1
    if n == '.': mode, uid, gid = stat.S_IFDIR | tmode, tuid, tgid
    else: mode, uid, gid = st.st_mode, 0, 0
    if stat.S_ISLNK(mode): data = os.readlink(p).encode()
    elif stat.S_ISREG(mode): data = open(p, 'rb').read()
    else: data = b''
    nm = n.encode() + b'\0'
    out += b'070707' + b'%06o%06o%06o%06o%06o%06o%06o%011o%06o%011o' % (0, ino, mode, uid, gid, 2 if stat.S_ISDIR(mode) else 1, 0, int(st.st_mtime), len(nm), len(data)) + nm + data
    line = f'{n}\t{mode:o}\t{uid}/{gid}'
    if not stat.S_ISDIR(mode):
        crc = subprocess.run(['cksum'], input=data, capture_output=True, check=True).stdout.split()[0].decode()      # POSIX cksum, as a bill of materials has it
        line += f'\t{len(data)}\t{crc}'
        if stat.S_ISLNK(mode): line += '\t' + os.readlink(p)
    lines.append(line)
out += b'070707' + b'%06o%06o%06o%06o%06o%06o%06o%011o%06o%011o' % (0, 0, 0, 0, 0, 1, 0, 0, 11, 0) + b'TRAILER!!!\0'
with gzip.GzipFile(payload, 'wb', 9, mtime=0) as f: f.write(bytes(out))
open(listing, 'w').write('\n'.join(lines) + '\n')
PY
  "${MKBOM:-mkbom}" -i "$work/$name.list" "$pkg/Bom"
  # no <bundle> entries: the Installer then puts the files where the package says, and does not go looking for
  # another copy of the app or plug-in on the disk to write over instead
  cat > "$pkg/PackageInfo" <<X
<?xml version="1.0" encoding="utf-8"?>
<pkg-info format-version="2" identifier="$id" version="$version" install-location="$where" auth="root" overwrite-action="upgrade" relocatable="false">
  <payload installKBytes="$kb" numberOfFiles="$files"/>
</pkg-info>
X
  lines="$lines<line choice=\"$name\"/>"
  choices="$choices
  <choice id=\"$name\" title=\"$title\" description=\"$desc\"><pkg-ref id=\"$id\"/></choice>
  <pkg-ref id=\"$id\" version=\"$version\" installKBytes=\"$kb\" auth=\"root\">#$name.pkg</pkg-ref>"
  echo "  $name: $files files, $kb kB, into $where"
}

if [ -d "$src/OpenHorn.app" ]; then
  mkdir -p "$work/app.root"
  cp -R "$src/OpenHorn.app" "$work/app.root/"
  chmod 755 "$work/app.root/OpenHorn.app/Contents/MacOS/"*
  part app com.pixtorium.openhorn.app "OpenHorn" "The application: play from a wind controller, a keyboard or the screen. Into Applications." /Applications "775 0 80"
fi
plug="$work/plugin.root"
mkdir -p "$plug/Components" "$plug/VST3" "$plug/CLAP"
for pair in OpenHorn.component:Components OpenHorn.vst3:VST3 OpenHorn.clap:CLAP; do
  b=${pair%%:*}; d=${pair##*:}
  [ -d "$src/$b" ] || { echo "missing $src/$b" >&2; exit 1; }
  cp -R "$src/$b" "$plug/$d/"
done
part plugin com.pixtorium.openhorn.plugin "OpenHorn plug-in" "For Logic and other hosts: Audio Unit, VST3 and CLAP. Into /Library/Audio/Plug-Ins." /Library/Audio/Plug-Ins "755 0 0"

cat > "$work/flat/Distribution" <<X
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="1">
  <title>OpenHorn $version</title>
  <options customize="allow" require-scripts="false" hostArchitectures="arm64"/>
  <domains enable_anywhere="false" enable_currentUserHome="false" enable_localSystem="true"/>
  <choices-outline>$lines</choices-outline>$choices
</installer-gui-script>
X

# The package is a xar archive: a header, the table of contents (XML, zlib), then the files as they are. Written
# here and not by the xar program: on Linux that one adds an <ext2> entry to every file, which rcodesign, signing the
# package afterwards, does not read.
python3 - "$work/flat" "$work/out.pkg" <<'PY'
import hashlib, os, struct, sys, time, zlib
from xml.sax.saxutils import escape
flat, out = sys.argv[1], sys.argv[2]
heap = bytearray(20)                      # the first 20 bytes: the SHA-1 of the compressed table of contents
ids = [0]
def entry(name, path, indent):
    ids[0] += 1
    d = open(path, 'rb').read()
    h = hashlib.sha1(d).hexdigest()
    off = len(heap); heap.extend(d)
    return (f'{indent}<file id="{ids[0]}"><name>{escape(name)}</name><type>file</type><mode>0644</mode><uid>0</uid><gid>0</gid>'
            f'<data><archived-checksum style="sha1">{h}</archived-checksum><extracted-checksum style="sha1">{h}</extracted-checksum>'
            f'<size>{len(d)}</size><offset>{off}</offset><encoding style="application/octet-stream"/><length>{len(d)}</length></data></file>\n')
x = entry('Distribution', f'{flat}/Distribution', '  ')
for pkg in sorted(n for n in os.listdir(flat) if n.endswith('.pkg')):
    ids[0] += 1
    x += f'  <file id="{ids[0]}"><name>{escape(pkg)}</name><type>directory</type><mode>0755</mode><uid>0</uid><gid>0</gid>\n'
    for n in ('Bom', 'PackageInfo', 'Payload'): x += entry(n, f'{flat}/{pkg}/{n}', '   ')
    x += '  </file>\n'
toc = ('<?xml version="1.0" encoding="UTF-8"?>\n<xar>\n <toc>\n  <checksum style="sha1"><size>20</size><offset>0</offset></checksum>\n'
       f'  <creation-time>{time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime())}</creation-time>\n{x} </toc>\n</xar>\n').encode()
z = zlib.compress(toc, 9)
heap[0:20] = hashlib.sha1(z).digest()
with open(out, 'wb') as f:
    f.write(struct.pack('>4sHHQQI', b'xar!', 28, 1, len(z), len(toc), 1))     # 1: SHA-1
    f.write(z); f.write(heap)
PY
mv "$work/out.pkg" "$out"
echo "wrote $out"
