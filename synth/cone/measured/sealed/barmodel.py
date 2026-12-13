# Baritone v4: mouthpiece at its design place on the cork, reed give 4.5 cc (the tenor's scaled) instead of 9 cc lumped at the tip.
import sys, json, numpy as np
import duct, alto as A
base=json.load(open(sys.argv[1])); cal=json.load(open('baritone_cal.json')); CYL=float(sys.argv[4]); REED=float(sys.argv[5]); oldM=21
hn=duct.Horn('baritone'); b=hn.build(neck=cal['neck'],reed=REED,cyl=CYL,tclosed=cal['tclosed']); N,order=hn.tune(b,hn.holes0,passes=2); M=b['mp_cells']
print('air %.1f C, cells %d, mouthpiece %d cells'%(b['air_c'],N,M)); print('hole r',' '.join('%.1f'%(r*1e3) for n,r in order)); print('real  ',' '.join('%.1f'%(r*1e3) for r in hn.real))
try: order=A.add_palm(N,order,b,hn.palm); print('palm r',' '.join('%.1f'%(r*1e3) for n,r in order[15:]),'real',' '.join('%.1f'%(r*1e3) for r in hn.palm))
except ValueError as e: print('palm keys:',e)
src="bore: digitised from M. Postma's published profile graph (a mid-century baritone to low B flat); hole diameters: his table; mouthpiece as a duct: the tenor's design scaled by 1.15 (no measured baritone interior was found), at its design place on the cork; reed give 4.5 cc lumped at the tip (a tenor reed's measured 3.2 cc scaled; it was 9 cc, the calibration's limit); air calibrated on the lowest note; holes placed by alto.tune"
json.dump(dict(N=int(N),order=[[int(a),float(r)] for a,r in order],apex=0,hole_nl=hn.g.get('hole_nl',0.5),bore=b,calibration=dict(neck=cal['neck'],reed=REED,cyl=CYL,tclosed=cal['tclosed'],air=b['air_c']),source=src),open(sys.argv[2],'w'))
m=json.loads(json.dumps(base)); rp,rh=A.bore_arrays(b,N); x0,vmp,th=A.mouthpiece(b)
m.update(n_cells=N,holes=[dict(node=int(n),radius=float(r)) for n,r in order],tune=[],air_c=b['air_c'],vents=[dict(note=v['note'],node=v['node']-oldM+M,radius=v['radius']) for v in base['vents']],
  bore=dict(rp=[float(v) for v in rp],rh=[float(v) for v in rh],x0=float(x0),vmp=float(vmp),t_hole=float(th),t_closed=float(A.closed_chimney(b))))
m['note_voicing']=[]; m['note']="Baritone v4 (2026-12-13; ours, to confirm): "+src+". Reed and player: baritone_v3.json, not yet fitted to this horn."
json.dump(m,open(sys.argv[3],'w'),indent=1); print('holes',len(order),'vents',m['vents'],'old air',base['air_c'])
