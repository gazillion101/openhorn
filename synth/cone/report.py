import sys,json,numpy as np; sys.path.insert(0,'cone'); import fit, alto as A, spec
fit._init()
def share(h): P=10**(np.array(h)/10); return 10*np.log10(P[0]/P.sum())
for v in sys.argv[1:]:
    R=json.load(open(f'cone/fit_result_{v}.json')); p=R['params']
    if 'a_phys' not in p: p['a_phys']=0.0
    if 'a_hi' not in p: p['a_hi']=0.0
    def sim(m,d):
        fs=A.FS; n=int(0.6*fs); t=np.arange(n)/fs; env=np.clip(t/0.02,0,1)*p['g_'+d]*p['pM']
        H=p.get('H_'+d,p.get('H')); q=p.get('qr_'+d,p.get('qr'))
        out,_=fit._M.note(m,env,H=H,fr=p['fr'],qr=q,pM=p['pM'],a_lo=p['a_lo'],a_hi=p['a_hi'],wid=p['wid'],a_phys=p['a_phys'])
        return spec.harm(out[int(.3*fs):int(.58*fs)],fs,A.midi_f(m),16)
    print(f"== {v}: fit loss {R['loss']:.2f}")
    for d in fit.DYNS:
        e=[];b=[];c=[]
        for m in A.FIRST:
            r=sim(m,d); t=fit._T[f'{m}_{d}']['H'][:16]
            if r is None: e.append(25);b.append(-25);c.append(np.nan);continue
            e.append(np.mean(np.minimum(np.abs(r[1][:12]-np.array(t[:12])),25))); b.append(share(r[1])-share(t)); c.append(1200*np.log2(r[0]/A.midi_f(m)))
        print(f"  {d}: harm err {np.mean(e):4.1f} dB | fundamental vs real {np.mean(b):+5.1f} dB (worst {min(b):+.0f}) | pitch |c| mean {np.nanmean(np.abs(c)):3.0f} max {np.nanmax(np.abs(c)):3.0f}")
    print("  params:", {k:(round(v_,5) if v_<1 else round(v_,2)) for k,v_ in p.items()})
