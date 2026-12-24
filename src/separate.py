"""Local, chunked two-stem export for SimpPear. No network or dynamic model imports."""
import sys, wave, hashlib, os
from pathlib import Path
import av
import numpy as np
import torch, torchaudio

model, song, out = map(Path, sys.argv[1:])
with model.open('rb') as f:
    if hashlib.file_digest(f, 'sha256').hexdigest() != 'a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816'.lower():
        raise ValueError('Unexpected Hybrid Demucs checkpoint')
torch.set_num_threads(min(6, os.cpu_count() or 2))
net=torchaudio.models.hdemucs_high(sources=['drums','bass','other','vocals'])
net.load_state_dict(torch.load(model, map_location='cpu', weights_only=True))
net.eval()
rate=44100
piece=rate*6
overlap=rate//2
def frames():
    with av.open(str(song),options={'protocol_whitelist':'file'}) as container:
        r=av.AudioResampler(format='fltp',layout='stereo',rate=rate)
        for frame in container.decode(audio=0):
            for part in r.resample(frame):
                yield torch.from_numpy(part.to_ndarray())
        for part in r.resample(None):
            yield torch.from_numpy(part.to_ndarray())
@torch.inference_mode()
def predict(chunk):
    size=chunk.shape[1]
    mono=chunk.mean(dim=0)
    scale=mono.std(unbiased=False).clamp(min=1e-5)
    normalized=(chunk-mono.mean())/scale
    data=torch.nn.functional.pad(normalized,(0,piece-size))
    stems=net(data.unsqueeze(0))[0,:,:,:size]
    return chunk-stems[3]*scale
def dump(f,a):
    samples=(a.T.clamp(-1,1)*32767).numpy().astype('<i2')
    f.writeframesraw(samples.tobytes())
buf=torch.zeros((2,0))
last=None
fade=torch.linspace(0,1,overlap)
@torch.inference_mode()
def emit(f,block,final):
    global last
    a=predict(block)
    if last is not None:
        n=min(overlap,a.shape[1])
        a[:,:n]=a[:,:n]*fade[:n]+last[:,:n]*(1-fade[:n])
    if final:dump(f,a)
    else:
        dump(f,a[:,:-overlap])
        last=a[:,-overlap:].clone()
temp=out.with_suffix('.wav.'+str(os.getpid())+'.part')
try:
    with temp.open('xb') as file, wave.open(file,'wb') as f:
        f.setparams((2,2,rate,0,'NONE','not compressed'))
        for chunk in frames():
            buf=torch.cat((buf,chunk),dim=1)
            while buf.shape[1]>=piece:
                emit(f,buf[:,:piece],False)
                buf=buf[:,piece-overlap:]
        if buf.shape[1]==0:raise ValueError('Empty audio')
        emit(f,buf,True)
    if out.exists():raise FileExistsError(out)
    temp.rename(out)
finally:
    temp.unlink(missing_ok=True)
