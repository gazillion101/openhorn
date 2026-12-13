import sys, json, subprocess, numpy as np, soundfile as sf
import os, tempfile
RT=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../../../rt'); W=tempfile.mkdtemp()
json.dump({"enabled": False, "gain": 1.0}, open(W+"/b.json","w"))
for path in sys.argv[1:]:
    m=json.load(open(path)); lo=49+m['pitch']; hi=lo+31+max(0,len(m['holes'])-15)
    for cc in (60,95):
        ev=[]; t=0.2; want=[]
        for n in range(lo,hi+1): ev+=[[t,0xB0,2,cc],[t,0x90,n,100],[t+0.9,0xB0,2,0],[t+0.92,0x80,n,0]]; want.append((t,n)); t+=1.2
        json.dump(ev,open(W+'/p_ev.json','w')); subprocess.run([RT+'/target/release/replay',path,W+'/p_ev.json',W+'/p.wav','--chain',W+'/b.json','--volume','0.5'],check=True,capture_output=True)
        x,fs=sf.read(W+'/p.wav'); x=x if x.ndim==1 else x[:,0]; out=[]
        for t,n in want:
            s=x[int((t+0.45)*fs):int((t+0.85)*fs)]; f0=440*2**((n-69)/12)
            if np.sqrt(np.mean(s**2))<1e-4: out.append('  --'); continue
            S=np.abs(np.fft.rfft(s*np.hanning(len(s)),1<<18)); f=np.fft.rfftfreq(1<<18,1/fs)
            def pk(fc):
                b=(f>fc*0.86)&(f<fc*1.16); i=np.argmax(S[b]); return f[b][i],S[b][i]
            f1,a1=pk(f0); f2,a2=pk(2*f0); fl,al=pk(f0/2)
            out.append(' low' if al>0.3*max(a1,a2) else ' oct' if a1<0.03*a2 else '%+4.0f'%(1200*np.log2(f1/f0)))
        print(path.split('/')[-1],'cc',cc,'notes %d-%d cents:'%(lo,hi),' '.join(out))
