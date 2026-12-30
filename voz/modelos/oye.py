# Alineador de Meta -> ONNX. Entran 20 s de voz a 16 kHz, sale lo que suena cada 20 ms.
import torch,torchaudio,os,warnings; warnings.filterwarnings('ignore'); torch.hub.set_dir('meta')
B=torchaudio.pipelines.MMS_FA; m=B.get_model(with_star=False).eval(); print(type(m).__name__,B.get_labels(star=None)); N=320000+80
import soundfile as sf,numpy as np
class W(torch.nn.Module):
    def __init__(s,m): super().__init__(); s.m=m
    def forward(s,x): return s.m(x)[0]
for p in m.modules():
    for h in list(getattr(p,'_forward_pre_hooks',{}).values()): print('norma por pesos en',type(p).__name__); 
try:
    for p in m.modules():
        if hasattr(p,'weight_g') : torch.nn.utils.remove_weight_norm(p)
        elif torch.nn.utils.parametrize.is_parametrized(p): torch.nn.utils.parametrize.remove_parametrizations(p,'weight')
except Exception as e: print('ojo',e)
a,_=sf.read('voz/s77.wav',start=16000*60,frames=N,dtype='float32'); a=(a-a.mean())/(a.std()+1e-6); x=torch.from_numpy(a)[None].cuda()
c=W(m).cuda().eval()
with torch.no_grad():
    r=c(x); print('sale',tuple(r.shape),'suma',float(r[0,0].exp().sum())); h=c.half()(x.half()).float()
    r,h=r.log_softmax(-1),h.log_softmax(-1); print('a la mitad: igual letra en',float((r.argmax(-1)==h.argmax(-1)).float().mean()),'diferencia media',float((r.exp()-h.exp()).abs().mean()))
torch.set_grad_enabled(False); torch.onnx.export(c,(x.half(),),'onnx/oye.onnx',input_names=['voz'],output_names=['suena'],opset_version=17,dynamo=False)
print(os.path.getsize('onnx/oye.onnx')//2**20,'MB')
