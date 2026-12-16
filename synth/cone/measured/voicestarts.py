"""usage: voicestarts.py IN.json OUT.json   voice every note for clean starts only: per note, the pressure / opening / damping
factors with the fewest wrong starts (a fault in ordinary playing counts double); on a tie, the note keeps what it has, else the mildest."""
import json, subprocess, sys, re, itertools, os
import tempfile
RT = str(__import__('pathlib').Path(__file__).resolve().parents[3] / 'rt'); S = tempfile.mkdtemp(prefix='ohv3_')
a = json.load(open(sys.argv[1])); P = a['pitch']; tag = os.path.basename(sys.argv[2])
def starts(m):
    p = f'{S}/v3_{tag}'; json.dump(m, open(p, 'w')); sp = {}
    for l in subprocess.run([f'{RT}/target/release/speaks', p], capture_output=True, text=True, cwd=RT).stdout.splitlines():
        mm = re.match(r'\s*(\d+)\s+(.*)', l)
        if mm and not l.startswith('wrong'): sp[int(mm.group(1))] = [] if mm.group(2).strip() == '.' else mm.group(2).split()
    return sp
bad = lambda sp: sum(2 if re.match(r'(tongue|swell)0\.(45|7):', s) else 1 for s in sp)
def build(sel):
    m = json.loads(json.dumps(a)); cur = {e['note']: e for e in m['note_voicing']}
    for sn, kv in sel.items(): cur.setdefault(sn - P, {'note': sn - P, 'g': 1.0, 'h': 1.0, 'qr': 1.0}).update(kv)
    m['note_voicing'] = [cur[n] for n in sorted(cur)]; return m
base = starts(a); notes = sorted(base); best = {sn: (bad(base[sn]), 0.0, None) for sn in notes}
LIPS = (1.0, 0.85, 0.7) if os.environ.get('LIP') else (1.0,)        # LIP=1: the notes on the neck vent may also take the lip further in
for g, h, qr, lip in itertools.product((0.8, 1.0, 1.25), (0.6, 0.85, 1.0, 1.2, 1.45), (0.7, 1.0, 2.5), LIPS):
    kv = {'g': g, 'h': h, 'qr': qr, 'lip': lip}; sp = starts(build({sn: (kv if sn - P >= 72 else {'g': g, 'h': h, 'qr': qr, 'lip': 1.0}) for sn in notes})); mild = abs(g - 1) + abs(h - 1) + abs(qr - 1) / 3 + abs(lip - 1)
    for sn in notes:
        k = bad(sp.get(sn, []))
        if lip != 1.0 and sn - P < 72: continue
        if k < best[sn][0] or (k == best[sn][0] and best[sn][2] is not None and mild < best[sn][1]): best[sn] = (k, mild, kv)
out = build({sn: kv for sn, (k, _, kv) in best.items() if kv}); sp = starts(out); json.dump(out, open(sys.argv[2], 'w'), indent=1)
for sn in notes:
    if best[sn][2] or sp.get(sn): print(sn, best[sn][2] or 'kept', '|', ' '.join(sp.get(sn, [])) or '.')
print('wrong starts', sum(len(v) for v in base.values()), '->', sum(len(v) for v in sp.values()), '; in ordinary playing', sum(1 for v in base.values() for s in v if re.match(r'(tongue|swell)0\.(45|7):', s)), '->', sum(1 for v in sp.values() for s in v if re.match(r'(tongue|swell)0\.(45|7):', s)))
