# Soprano v8: geometry json and playable model from the sealed-measurement build (sopgeom_u.json) and soprano_v7's reed and player.
import sys, json, numpy as np
import duct, alto as A
g=json.load(open(sys.argv[1])); base=json.load(open(sys.argv[2])); AIR=float(sys.argv[5]); EXT=g['ext']; kw=g['kw']; N=g['N']; order=[(int(n),float(r)) for n,r in g['order']]
hn=duct.Horn('soprano'); h=dict(hn.h); hn.h=h; h['wedge']=[tuple(q) for q in g['wedge']]
hn.prof=[[0.0,hn.prof[0][1]-0.0304*EXT]]+[[x+EXT,r] for x,r in hn.prof]
b=hn.build(reed=1e-9,**kw); b['air_c']=AIR; M=b['mp_cells']; E=int(round(EXT/A.DX))
order=A.add_palm(N,order,b,hn.palm)
src="bore: digitised from M. Postma's published profile graph (a modern soprano), the neck's cone continued 21 mm up to the 9.2 mm entrance given by Chen, Smith and Wolfe (Acoustics Australia 2009); mouthpiece: a plain duct of their measured length and volume (44 mm, 2.25 cc); tone holes (measured diameters) placed where their impedance, measured with the reed removed and sealed, has its first resonances (sealed, at 24 C: octaves within 16 c of theirs); no lumped reed volume; palm-key holes by alto.add_palm"
json.dump(dict(N=int(N),order=[[int(a),float(r)] for a,r in order],apex=0,hole_nl=hn.g.get('hole_nl',0.5),bore=b,calibration=dict(neck_longer=EXT,neck_entrance_r=hn.prof[0][1],wedge=g['wedge'],cyl=kw['cyl'],tclosed=kw['tclosed'],room=g['room'],air=AIR),source=src),open(sys.argv[3],'w'))
m=json.loads(json.dumps(base)); rp,rh=A.bore_arrays(b,N); x0,vmp,th=A.mouthpiece(b); oldM=8
m.update(n_cells=N,holes=[dict(node=int(n),radius=float(r)) for n,r in order],tune=[],air_c=AIR,reed_span=b['reed_span'],pitch=7,
  vents=[dict(note=v['note'],node=v['node']-oldM+M+E,radius=v['radius']) for v in base['vents']],
  bore=dict(rp=[float(v) for v in rp],rh=[float(v) for v in rh],x0=float(x0),vmp=float(vmp),t_hole=float(th),t_closed=float(A.closed_chimney(b))))
m['note_voicing']=[]; m['note']="Soprano v8 (2026-12-13; ours, to confirm): "+src+". Reed and player: soprano_v7.json, not yet fitted to this horn."
json.dump(m,open(sys.argv[4],'w'),indent=1); print('cells',N,'mouthpiece',M,'holes',len(order),'vents',m['vents'],'tip r mm %.2f'%(rp[0]*1e3),'vmp',vmp)
