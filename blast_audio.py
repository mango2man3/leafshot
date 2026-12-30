import numpy as np,json
from scipy import signal,io
s=json.load(open('blast.json'))
sr=44100;N=8*sr;r=np.random.default_rng(144)
out=np.zeros((N,2))
def put(t,y,pan=0):
 i=int(t*sr)
 if i>=N or i<0:return
 n=min(len(y),N-i);out[i:i+n]+=y[:n,None]*np.sqrt([1-pan,1+pan])
def band(n,lo,hi):
 a=signal.sosfilt(signal.butter(2,[lo,hi],btype='bandpass',fs=sr,output='sos'),r.normal(size=n))
 return a/(a.std()+1e-9)
def tap(t,f,g,pan=0,dec=.045,sharp=1):
 x=np.arange(int(sr*dec*7))/sr
 pulse=np.sin(6.283*f*x*(1+.36*np.exp(-x/.018)))+.50*band(len(x),f*.6,f*2)
 y=pulse*np.exp(-x/dec)+sharp*.6*band(len(x),900,5600)*np.exp(-x/.007)
 put(t,g*y*(1-np.exp(-x/.0004)),pan)
tap(.45,150,.28)
for t in [.46,.49,.53,.63,.75,.9]:tap(t,r.uniform(220,600),.07)
for t,stop,pan in [(.5,3,-.5),(3,3.85,0),(3.85,4.7,.5)]:
 x=np.arange(round((stop-t)*sr))/sr
 put(t,band(len(x),3000,9400)*(.022+.009*np.sin(x*105)),pan)
 x=np.arange(sr*2)/sr
 put(stop,(band(len(x),38,138)*.56+band(len(x),170,1080)*.31+band(len(x),2200,7300)*.17*np.exp(-x/.08))*np.exp(-x/.31)*(1-np.exp(-x/.003)),pan)
 for k in range(26):tap(stop+r.uniform(.06,1.2),r.uniform(75,330),r.uniform(.025,.095),r.uniform(-.65,.65),.04)
for t in np.arange(0,2,.24):tap(t,92,.055,.6)
tap(5.3,84,.19,.45)
for t in [6.62,6.76]:
 x=np.arange(6500)/sr;put(t,.035*np.sin(x*np.pi/.147)**2*np.sin(6.28*x*(r.uniform(1800,2130)+3000*x-19700*x*x)))
for i in range(2):out[:,i]+=.004*band(N,160,660)
out*=np.minimum(1,(N-1-np.arange(N))/6000)[:,None]
io.wavfile.write('blast.wav',sr,(29500*np.tanh(out*1.45)).astype('int16'))
