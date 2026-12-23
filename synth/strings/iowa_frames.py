"""Steady frames of the Iowa bowed-string files: pitch and harmonic amplitudes of each.
usage: iowa_frames.py DIR OUT.json LOWEST_OPEN_MIDI_BY_STRING (e.g. C=36,G=43,D=50,A=57)"""
import sys, os, json, glob, numpy as np, soundfile as sf
OPEN=dict((k,int(v)) for k,v in (x.split('=') for x in sys.argv[3].split(',')))
N=8192; out=[]
for f in sorted(glob.glob(sys.argv[1]+'/*.aif*')):
    b=os.path.basename(f).split('.'); dyn,sul=(b[3],b[2][3:]) if b[2].startswith('sul') else (b[2],b[3][3:])
    x,fs=sf.read(f); x=x.mean(1) if x.ndim>1 else x
    w=np.hanning(N); fr=np.fft.rfftfreq(N,1/fs); peak=np.sqrt(np.mean(x**2))*3; prev=None; kept=0
    for a in range(0,len(x)-N,N//2):
        y=x[a:a+N]; r=np.sqrt(np.mean(y**2))
        if r<0.15*peak: prev=None; continue
        X=np.abs(np.fft.rfft(y*w))/w.sum()*2; tot=np.sum(X**2)
        o=OPEN[sul]; best=None
        for mm in range(o,o+34):
            for d in np.linspace(-0.5,0.45,20):
                f0=440*2**((mm+d-69)/12); g=lambda q: X[int(round(q*f0/fr[1]))] if q*f0<fs/2-100 else 0.0
                sc=sum(g(h)-g(h-0.5) for h in range(1,11))
                if best is None or sc>best[0]: best=(sc,f0)
        f0=best[1]; m=69+12*np.log2(f0/440); H=[]; he=0
        for h in range(1,int(10000/f0)+1):
            c=h*f0/fr[1]; i0=int(c)-2; seg=X[max(0,i0):i0+6]; H.append(float(seg.max())); he+=np.sum(seg**2)
        steady = prev is not None and abs(prev-m)<0.1
        prev=m
        if steady and abs(m-round(m))<0.3 and he/tot>0.85:
            out.append(dict(dyn=dyn,sul=sul,midi=round(float(m),2),f0=float(f0),rms=float(r),harm=H)); kept+=1
    print(os.path.basename(f),kept,flush=True)
json.dump(out,open(sys.argv[2],'w')); print(len(out),"frames")
import collections; c=collections.Counter((n['sul'],int(round(n['midi']))) for n in out); print(sorted(c.items()))
