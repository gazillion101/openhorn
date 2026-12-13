# Tenor geometry on the measured (sealed) resonances at room temperature; then where it plays with a reed give and warm air.
import sys, json, numpy as np
import duct, alto as A
hn=duct.Horn('tenor'); h=hn.h; ks=sorted(h['meas']); cal=json.load(open('tenor_cal.json')); kw=dict(cyl=cal['cyl'],neck=cal['neck'],tclosed=cal['tclosed'])
off=np.interp(range(16), ks, [1200*np.log2(h['meas'][k][0]/A.midi_f(A.FIRST[k])) for k in ks]); off[0]-=float(sys.argv[2])
bs=hn.build(shut=True,**kw); N,order=hn.tune(bs,hn.holes0,passes=2,voicing=list(off)); room=bs['air_c']
print('sealed: air %.1f C, N %d, mouthpiece %d cells'%(room,N,bs['mp_cells'])); print('hole r mm', ' '.join('%.1f'%(r*1e3) for n,r in order)); print('real     ', ' '.join('%.1f'%(r*1e3) for r in hn.real))
pk=hn.peaks(bs,N,order); print('octave err c', ' '.join('%+.0f'%(1200*np.log2(pk[k][1]/pk[k][0]/2)-1200*np.log2(h['meas'][k][1]/h['meas'][k][0]/2)) for k in ks),'| first peak err',' '.join('%+.0f'%(1200*np.log2(pk[k][0]/h['meas'][k][0])) for k in ks))
for reed,air in ((1e-9,27),(1.7e-6,27),(2.5e-6,27),(3.2e-6,27),(3.2e-6,30),(4.0e-6,30)):
    b=hn.build(reed=reed,**kw); b['air_c']=air; pk=hn.peaks(b,N,order)
    print('reed give %.1f cc, air %.0f C | first register c:'%(reed*1e6,air),' '.join('%+.0f'%(1200*np.log2(pk[k][0]/A.midi_f(A.FIRST[k]))) for k in range(16)),'| second register c:',' '.join('%+.0f'%(1200*np.log2(pk[k][1]/A.midi_f(A.FIRST[k])/2)) for k in range(16)),flush=True)
json.dump(dict(N=int(N),order=[[int(n),float(r)] for n,r in order],room=room,kw=kw),open(sys.argv[1],'w'))
