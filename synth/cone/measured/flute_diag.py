import sys, json, subprocess, numpy as np, soundfile as sf
sys.path.insert(0,'.'); import clarinet_model as M
S=M.S; RT=M.RT
def render(m, ev, tag='dg'):
    json.dump(m,open(S+f'/{tag}.json','w')); json.dump(ev,open(S+f'/{tag}e.json','w'))
    subprocess.run([RT+'/target/release/replay',S+f'/{tag}.json',S+f'/{tag}e.json',S+f'/{tag}.wav','--chain',S+'/nochain.json','--size','0'],check=True,capture_output=True)
    return sf.read(S+f'/{tag}.wav')
def harmonics(m, n, cc=90, tag='dg'):
    ev=[[0.1,0x90,n,100]]+[[0.1+0.002*i,0xB0,2,int(cc*i/10)] for i in range(11)]+[[1.1,0xB0,2,0],[1.12,0x80,n,0]]
    x,fs=render(m,ev,tag); s=x[int(0.6*fs):int(1.0*fs)]; X=np.abs(np.fft.rfft(s*np.hanning(len(s)))); f=np.fft.rfftfreq(len(s),1/fs)
    f0=M.f0(s,fs,130,2500); H=[]
    for k in range(1,9):
        i=int(round(k*f0/(f[1]))); H.append(X[max(i-3,0):i+4].max())
    nz=np.median(X[(f>3000)&(f<8000)])
    return round(f0), [round(20*np.log10(h/H[0]+1e-9)) for h in H], round(20*np.log10(nz/H[0]+1e-9))
def slur(m, a, b, cc=90, lip=0, up_cc=None, tag='dg'):
    ev=[[0.1,0x90,a,100]]+[[0.1+0.002*i,0xB0,2,int(cc*i/10)] for i in range(11)]
    if lip: ev.append([0.1,0xE0,(8192+lip)&127,(8192+lip)>>7])
    ev+=[[0.7,0x90,b,100],[0.71,0x80,a,0]]
    if up_cc: ev+=[[0.7+0.002*i,0xB0,2,int(cc+(up_cc-cc)*i/10)] for i in range(11)]
    ev+=[[1.5,0xB0,2,0],[1.52,0x80,b,0]]; ev.sort(key=lambda e:e[0])
    x,fs=render(m,ev,tag); s=x[int(1.15*fs):int(1.45*fs)]
    if np.sqrt((s**2).mean())<1e-3: return '-'
    f=440*2**((b-69)/12); st=12*np.log2(M.f0(s,fs,f*0.28,f*2.6)/f); return '=' if abs(st)<1.5 else 'L' if abs(st+12)<1.5 else f'{st:+.0f}'
if __name__=='__main__':
    m=json.load(open(RT+'/flute_v1.json'))
    for n in (60,67,72,76,81,84): print(n, [harmonics(m,n,cc) for cc in (50,90,127)])
    print('slur up an octave  ', ' '.join(slur(m,n-12,n,cc) for cc in (50,90,127) for n in range(74,86,2)))
    print('slur up a step     ', ' '.join(slur(m,n-1,n,cc) for cc in (50,90,127) for n in range(72,86,2)))
    print('swell 60->127 on up', ' '.join(slur(m,n,n,60,up_cc=127) for n in range(74,86)))
    print('swell 60->127 on lo', ' '.join(slur(m,n,n,60,up_cc=127) for n in range(60,74)))
    print('lip +2000 / -2000 up', ' '.join(slur(m,n,n,90,lip=l) for l in (2000,-2000,6000,-6000) for n in range(74,86,3)))
def levels(m, notes=range(60, 86), ccs=(50, 90, 127), tag='lv'):
    """dB (arbitrary reference) of each note at each breath, tongued."""
    ev=[]; marks=[]; t=0.3
    for cc in ccs:
        for n in notes:
            ev.append([t,0x90,n,100]); ev+=[[t+0.002*i,0xB0,2,int(cc*i/10)] for i in range(11)]; ev+=[[t+0.6,0xB0,2,0],[t+0.62,0x80,n,0]]; marks.append((t,n,cc)); t+=0.9
    ev.sort(key=lambda e:e[0]); x,fs=render(m,ev,tag)
    return {(n,cc): float(20*np.log10(np.sqrt((x[int((t0+0.3)*fs):int((t0+0.58)*fs)]**2).mean())+1e-9)) for t0,n,cc in marks}
def knock(m, a, b, cc=90, tag='kn'):
    """Slurs a-b-a-b...: dB of the loudest 5 ms above 3 kHz within 40 ms after a change of fingering, against the
    loudest 5 ms above 3 kHz in the held notes; and whether both notes sound in tune."""
    import scipy.signal as sg
    ev=[[0.1,0x90,a,100]]+[[0.1+0.002*i,0xB0,2,int(cc*i/10)] for i in range(11)]; t=0.7; T=[]
    for i in range(8):
        n,o=(b,a) if i%2==0 else (a,b); ev+=[[t,0x90,n,100],[t+0.001,0x80,o,0]]; T.append(t); t+=0.3
    ev+=[[t,0xB0,2,0],[t+0.02,0x80,a,0]]; x,fs=render(m,ev,tag)
    bb,aa=sg.butter(4,3000/(fs/2),'high'); h=sg.lfilter(bb,aa,x); w=int(0.005*fs); e=np.sqrt(np.convolve(h**2,np.ones(w)/w,'same'))
    tr=max(e[int(t0*fs):int((t0+0.04)*fs)].max() for t0 in T); st=max(e[int((t0+0.15)*fs):int((t0+0.28)*fs)].max() for t0 in T)
    return round(20*np.log10(tr/st+1e-9),1)
