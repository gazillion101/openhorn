#!/usr/bin/env bash
# The plug-in's installer for macOS: a package that puts the Audio Unit, the VST3 and the CLAP into
# /Library/Audio/Plug-Ins (for every user of the Mac; the Installer asks for an administrator's password).
# Built on Linux, from bundles that are already signed and notarized; the package is signed afterwards
# (a Developer ID Installer certificate) and notarized.
# usage: macos_pkg.sh FOLDER VERSION OUT.pkg     FOLDER holds OpenHorn.component, OpenHorn.vst3, OpenHorn.clap
# needs: mkbom (bomutils), cpio, gzip, python3. MKBOM names another mkbom: the one of nixpkgs (0.2) aborts on any input
# ("buffer overflow detected") unless it is built with hardeningDisable = [ "fortify" "fortify3" ].
set -euo pipefail
src=${1:?the folder with the bundles}; version=${2:?the version}; out=${3:?the package to write}
id=com.pixtorium.openhorn.plugin
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
root="$work/root"; plug="$root/Library/Audio/Plug-Ins"
mkdir -p "$plug/Components" "$plug/VST3" "$plug/CLAP" "$work/flat/openhorn.pkg"
n=0
for pair in OpenHorn.component:Components OpenHorn.vst3:VST3 OpenHorn.clap:CLAP; do
  b=${pair%%:*}; d=${pair##*:}
  [ -d "$src/$b" ] || { echo "missing $src/$b" >&2; exit 1; }
  cp -R "$src/$b" "$plug/$d/"; n=$((n + 1))
done
chmod -R u+rwX,go+rX,go-w "$root"
files=$(find "$root" | wc -l)
kb=$(du -sk "$root" | cut -f1)
# everything belongs to root:wheel, as Apple's own packages install into /Library
(cd "$root" && find . | cpio -o --format odc --owner 0:0 2>/dev/null | gzip -9 -n) > "$work/flat/openhorn.pkg/Payload"
"${MKBOM:-mkbom}" -u 0 -g 0 "$root" "$work/flat/openhorn.pkg/Bom"
cat > "$work/flat/openhorn.pkg/PackageInfo" <<X
<?xml version="1.0" encoding="utf-8"?>
<pkg-info format-version="2" identifier="$id" version="$version" install-location="/" auth="root" overwrite-action="upgrade" relocatable="false">
  <payload installKBytes="$kb" numberOfFiles="$files"/>
</pkg-info>
X
cat > "$work/flat/Distribution" <<X
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="1">
  <title>OpenHorn plug-in $version</title>
  <options customize="never" require-scripts="false" hostArchitectures="arm64"/>
  <domains enable_anywhere="false" enable_currentUserHome="false" enable_localSystem="true"/>
  <choices-outline><line choice="plugin"/></choices-outline>
  <choice id="plugin" title="OpenHorn plug-in" description="Audio Unit, VST3 and CLAP, into /Library/Audio/Plug-Ins."><pkg-ref id="$id"/></choice>
  <pkg-ref id="$id" version="$version" installKBytes="$kb" auth="root">#openhorn.pkg</pkg-ref>
</installer-gui-script>
X
rm -f "$out"
# The package is a xar archive: a header, the table of contents (XML, zlib), then the files as they are. Written
# here and not by the xar program: on Linux that one adds an <ext2> entry to every file, which rcodesign, signing the
# package afterwards, does not read.
python3 - "$work/flat" "$work/out.pkg" <<'PY'
import hashlib, struct, sys, time, zlib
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
ids[0] += 1
x += f'  <file id="{ids[0]}"><name>openhorn.pkg</name><type>directory</type><mode>0755</mode><uid>0</uid><gid>0</gid>\n'
for n in ('Bom', 'PackageInfo', 'Payload'): x += entry(n, f'{flat}/openhorn.pkg/{n}', '   ')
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
echo "wrote $out ($n bundles, $files files, $kb kB)"
