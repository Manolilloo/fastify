# Red de separar la voz -> ONNX. Entra el espectro (1,2050,801,2), salen las mascaras por banda sin juntar.
import torch,yaml,os,warnings,sys,time,torch.nn as nn; warnings.filterwarnings('ignore')
from ml_collections import ConfigDict
from mel_band_roformer import get_model_from_config; import mel_band_roformer as M
cfg=ConfigDict(yaml.load(open(os.path.dirname(M.__file__)+'/configs/config_vocals_mel_band_roformer.yaml'),yaml.FullLoader))
def load():
    m=get_model_from_config('mel_band_roformer',cfg); m.load_state_dict(torch.load('separador/MelBandRoformer.ckpt',map_location='cpu',weights_only=True)); return m.eval()
T=801
class Norm(nn.Module):
    def __init__(s,n): super().__init__(); s.register_buffer('g',(n.gamma*n.scale).detach().clone())
    def forward(s,x):
        y=x.float(); return (y/(y.pow(2).sum(-1,keepdim=True).sqrt().clamp(min=1e-12))).to(x.dtype)*s.g
class Att(nn.Module):
    def __init__(s,a,n):
        super().__init__(); s.norm=Norm(a.norm); s.qkv=a.to_qkv; s.gates=a.to_gates; s.out=a.to_out[0]; s.n=n
        f=a.rotary_embed.freqs.detach().float(); r=(torch.arange(n).float()[:,None]*f[None]); s.register_buffer('c',r.cos()[None,None]); s.register_buffer('s_',r.sin()[None,None])
    def rot(s,x):
        # parejas intercaladas: (a,b) -> (a*c-b*s, b*c+a*s)
        x=x.reshape(-1,8,s.n,32,2); a,b=x[...,0],x[...,1]; return torch.stack((a*s.c-b*s.s_,b*s.c+a*s.s_),-1).reshape(-1,8,s.n,64)
    def forward(s,x):
        x=s.norm(x); q,k,v=s.qkv(x).reshape(-1,s.n,3,8,64).permute(2,0,3,1,4).unbind(0); q,k=s.rot(q),s.rot(k)
        w=(torch.matmul(q*0.125,k.transpose(-1,-2))).softmax(-1); o=torch.matmul(w,v)*s.gates(x).transpose(1,2).unsqueeze(-1).sigmoid()
        return s.out(o.transpose(1,2).reshape(-1,s.n,512))
class Tr(nn.Module):
    def __init__(s,t,n):
        super().__init__(); a,f=t.layers[0]; assert len(t.layers)==1; s.a=Att(a,n); f=f.net; s.fn=Norm(f[0]); s.f1=f[1]; s.f2=f[4]; s.o=Norm(t.norm) if hasattr(t.norm,'gamma') else nn.Identity()
    def forward(s,x): x=s.a(x)+x; x=s.f2(nn.functional.gelu(s.f1(s.fn(x))))+x; return s.o(x)
class Core(nn.Module):
    def __init__(s,m):
        super().__init__(); s.register_buffer('ix',m.freq_indices.clone()); s.dims=m.band_split.dim_inputs
        s.bn=nn.ModuleList(Norm(f[0]) for f in m.band_split.to_features); s.bl=nn.ModuleList(f[1] for f in m.band_split.to_features)
        s.l=nn.ModuleList(nn.ModuleList((Tr(a,T),Tr(b,60))) for a,b in m.layers); s.m=m.mask_estimators[0].to_freqs
    def forward(s,x):
        x=x[0].index_select(0,s.ix).permute(1,0,2).reshape(1,T,-1)
        x=torch.stack([l(n(y)) for y,n,l in zip(x.split(s.dims,-1),s.bn,s.bl)],-2)[0]   # T 60 384
        for a,b in s.l: x=a(x.transpose(0,1)).transpose(0,1); x=b(x)
        # GLU a mano: DirectML junta mal la de siempre (Split + Sigmoid)
        def glu(y): n=y.shape[-1]//2; return y.narrow(-1,0,n)*(1/(1+torch.exp((-y.narrow(-1,n,n)).clamp(max=10))))
        return torch.cat([glu(f[0](y)) for y,f in zip(x.unbind(1),s.m)],-1).reshape(T,-1,2).permute(1,0,2)  # indices T 2
if __name__=='__main__':
    m=load(); c=Core(m).eval(); x=torch.randn(1,2050,T,2)*3
    import numpy as np; np.savez('onnx/voz-indices.npz',ix=m.freq_indices.numpy(),n=m.num_bands_per_freq.numpy())
    # contra el original, con un trozo de verdad
    import soundfile as sf; a,_=sf.read('audio/s77.wav',start=44100*60,frames=352800,dtype='float32'); a=torch.from_numpy(a.T.copy())[None]
    w=torch.hann_window(2048).cuda(); S=torch.stft(a[0].cuda(),2048,441,2048,window=w,return_complex=True); r=torch.view_as_real(S).permute(1,0,2,3).reshape(1,2050,T,2)
    with torch.no_grad():
        ref=m.cuda()(a.cuda())[0]; ref=ref.reshape(2,-1)
        def full(net,half):
            k=net(r.half() if half else r).float(); z=torch.zeros(2050,T,2,device='cuda').index_add_(0,m.freq_indices,k)/m.num_bands_per_freq.repeat_interleave(2)[:,None,None]
            Z=S*torch.view_as_complex(z.reshape(1025,2,T,2).permute(1,0,2,3).contiguous()); return torch.istft(Z,2048,441,2048,window=w)
        o=full(c.cuda(),0); n=min(o.shape[-1],ref.shape[-1]); d=lambda o:10*torch.log10(ref[:,:n].pow(2).sum()/(o[:,:n]-ref[:,:n]).pow(2).sum()).item()
        print('mi version contra la original',round(d(o),1),'dB'); c.half(); print('con numeros a la mitad',round(d(full(c,1)),1),'dB')
    torch.set_grad_enabled(False)
    torch.onnx.export(c,(r.half(),),'onnx/voz.onnx',input_names=['espectro'],output_names=['mascaras'],opset_version=17,dynamo=False,do_constant_folding=True)
    print(os.path.getsize('onnx/voz.onnx')//2**20,'MB')
