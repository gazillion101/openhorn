# Soprano geometry on the measured (sealed) resonances: neck cone continued to the published 9.2 mm entrance, mouthpiece 44 mm.
import sys, json, numpy as np
import duct, alto as A
EXT, CYL, WS, TC = 0.021, 0.014, 1.0, 0.005
WEDGE=[(0.0,51.0),(30.0,51.0)]
hn=duct.Horn('soprano'); h=dict(hn.h); hn.h=h; ks=sorted(h['meas']); h['wedge']=WEDGE
E=int(round(EXT/A.DX)); hn.prof=[[0.0,hn.prof[0][1]-0.0304*EXT]]+[[x+EXT,r] for x,r in hn.prof]; hn.holes0=[(n+E,r) for n,r in hn.holes0]
off=np.interp(range(16), ks, [1200*np.log2(h['meas'][k][0]/A.midi_f(A.FIRST[k])) for k in ks])
kw=dict(cyl=CYL,neck=1.0,tclosed=TC)
bs=hn.build(shut=True,**kw); N,order=hn.tune(bs,hn.holes0,passes=2,voicing=list(off)); room=bs['air_c']
print('sealed: air %.1f C, N %d, mouthpiece %d cells, neck entrance r %.2f mm'%(room,N,bs['mp_cells'],hn.prof[0][1]*1e3))
print('hole r mm', ' '.join('%.1f'%(r*1e3) for n,r in order)); print('real     ', ' '.join('%.1f'%(r*1e3) for r in hn.real))
pk=hn.peaks(bs,N,order); print('octave err c', ' '.join('%+.0f'%(1200*np.log2(pk[k][1]/pk[k][0]/2)-1200*np.log2(h['meas'][k][1]/h['meas'][k][0]/2)) for k in ks))
for reed in ():
    for air in (room,30.0,34.0):
        b=hn.build(reed=reed,**kw); b['air_c']=air; pk=hn.peaks(b,N,order)
        print('reed %.1f cc, air %.0f C: first peak against the note c:'%(reed*1e6,air),' '.join('%+.0f'%(1200*np.log2(pk[k][0]/A.midi_f(A.FIRST[k]))) for k in range(16)),'| octave stretch c:',' '.join('%+.0f'%(1200*np.log2(pk[k][1]/pk[k][0]/2)) for k in range(16)),flush=True)
json.dump(dict(N=int(N),order=[[int(n),float(r)] for n,r in order],room=room,kw=kw,ext=EXT,ws=WS,wedge=WEDGE),open(sys.argv[1],'w'))
