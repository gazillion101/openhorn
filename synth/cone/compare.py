import sys,numpy as np,soundfile as sf,glob; sys.path.insert(0,'cone'); import cone_sax as cs
def harm(x,fs,f0,n=20):
    S=np.abs(np.fft.rfft(x*np.hanning(len(x)),1<<19)); f=np.fft.rfftfreq(1<<19,1/fs)
    b=(f>f0*.85)&(f<f0*1.15); f0=f[b][np.argmax(S[b])]
    H=np.array([S[(f>h*f0*.97)&(f<h*f0*1.03)].max() for h in range(1,n+1)]); return f0,20*np.log10(H/H.max())
y,fs=sf.read("../data/iowa_alto/AltoSax.NoVib.ff.Ab3.stereo.aif"); y=y.mean(1)
i=np.argmax(np.abs(y)>0.1*np.abs(y).max()); print("real ff     ", np.round(harm(y[i+int(.3*fs):i+int(1.1*fs)],fs,207.65)[1]).astype(int))
for kw in [dict(rad=False), dict()] + [dict(**{k:v}) for k,v in [a.split("=") for a in sys.argv[1:]] for _ in [0]] if False else [dict(rad=False), dict()]:
    for g in (0.5,0.65):
        out,_,fs=cs.play("cone",207.65,g,**kw); f0,H=harm(out[int(.6*fs):int(1.4*fs)],fs,207.65)
        print(f"{'bell' if kw.get('rad',True) else 'nobell'} g{g} {f0:5.0f}Hz", np.round(H).astype(int))
