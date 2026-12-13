# Tenor v9: geometry json and playable model from the sealed-measurement build (tengeom.json) and an existing tenor's reed and player.
import sys, json, numpy as np
import duct, alto as A
g=json.load(open(sys.argv[1])); base=json.load(open(sys.argv[2])); AIR=float(sys.argv[5]); REED=float(sys.argv[6]); kw=g['kw']; N=g['N']; order=[(int(n),float(r)) for n,r in g['order']]
hn=duct.Horn('tenor'); b=hn.build(reed=REED,**kw); b['air_c']=AIR; M=b['mp_cells']
order=A.add_palm(N,order,b,hn.palm); print('palm r mm',' '.join('%.1f'%(r*1e3) for n,r in order[15:]),'real',' '.join('%.1f'%(r*1e3) for r in hn.palm))
src="bore: digitised from M. Postma's published profile graph (a modern tenor); mouthpiece as a duct (an open design's dimensions, place on the cork as calibrated before); tone holes (measured diameters) placed where the impedance of a tenor measured with the reed removed and sealed (Chen, Smith and Wolfe, Acoustics Australia 2009) has its first resonances (sealed, at 24.5 C: octaves within 9 c of theirs); reed give 2.8 cc lumped at the tip (their value for a tenor reed is 3.2 +- 0.5); air 26.5 C; palm-key holes by alto.add_palm"
json.dump(dict(N=int(N),order=[[int(a),float(r)] for a,r in order],apex=0,hole_nl=hn.g.get('hole_nl',0.5),bore=b,calibration=dict(kw,reed=REED,room=g['room'],air=AIR),source=src),open(sys.argv[3],'w'))
m=json.loads(json.dumps(base)); rp,rh=A.bore_arrays(b,N); x0,vmp,th=A.mouthpiece(b); assert N==base['n_cells'], (N,base['n_cells'])
m.update(holes=[dict(node=int(n),radius=float(r)) for n,r in order],tune=[],air_c=AIR,bore=dict(rp=[float(v) for v in rp],rh=[float(v) for v in rh],x0=float(x0),vmp=float(vmp),t_hole=float(th),t_closed=float(A.closed_chimney(b))))
m['note_voicing']=[]; m['note']="Tenor v9 (2026-12-13; ours, to confirm): "+src+". Reed and player: "+sys.argv[2].split('/')[-1]+", not yet fitted to this horn."
json.dump(m,open(sys.argv[4],'w'),indent=1); print('cells',N,'mouthpiece',M,'holes',len(order),'old holes',[h['node'] for h in base['holes']],'new',[n for n,r in order],'vents',m['vents'])
