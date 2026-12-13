# Baritone: a plausible reed give (the tenor's scaled) and warm air; the volume that was lumped at the tip becomes mouthpiece length.
import sys, json, numpy as np
from multiprocessing import Pool
import duct, alto as A
cal=json.load(open('baritone_cal.json'))
def ev(arg):
    cyl,reed=arg; hn=duct.Horn('baritone'); b=hn.build(neck=cal['neck'],reed=reed,cyl=cyl,tclosed=cal['tclosed'])
    try: N,order=hn.tune(b,hn.holes0,quick=True)
    except Exception as e: return (cyl,reed,None,str(e))
    pk=hn.peaks(b,N,order); st=[1200*np.log2(p[1]/p[0]/2) for p in pk]
    return (cyl,reed,b['air_c'],' '.join('%+.0f'%v for v in st),b['mp_cells'],' '.join('%.1f'%(r*1e3) for n,r in order))
if __name__=='__main__':
    hn=duct.Horn('baritone'); print('real hole r',' '.join('%.1f'%(r*1e3) for r in hn.real),'| old cal',cal)
    with Pool(8) as p:
        for r in p.imap(ev,[(c,v) for v in (4.5e-6,9.0e-6) for c in (0.017,0.025,0.033,0.041)]): print('cylinder %.0f mm, reed give %.1f cc: air %s C, mouthpiece %s cells | octave stretch %s | hole r %s'%(r[0]*1e3,r[1]*1e6,r[2] if r[2] is None else round(r[2],1),r[4] if len(r)>4 else '',r[3],r[5] if len(r)>5 else ''),flush=True)
