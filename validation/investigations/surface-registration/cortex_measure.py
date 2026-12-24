"""The average person's measure on fsLR's 164k sphere, from the sixty: python measure_ref.py <method> <name>; and middle.surf.gii of heads."""
import sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from common import *
IJ=[(0,0),(0,1),(0,2),(1,1),(1,2),(2,2)]
def measure(sphere, cortex, faces):
    p=on_sphere(sphere,1.0); a,b,c=(cortex[faces[:,k]] for k in range(3)); e1,e2=b-a,c-a
    g11,g12,g22=(np.einsum("ij,ij->i",x,y) for x,y in((e1,e1),(e1,e2),(e2,e2))); det=np.maximum(g11*g22-g12**2,1e-12)
    area=0.5*np.sqrt(det); a,b,c=(p[faces[:,k]] for k in range(3)); p1,p2=b-a,c-a
    v=np.stack([(g22*p1[:,i]*p1[:,j]-g12*(p1[:,i]*p2[:,j]+p2[:,i]*p1[:,j])+g11*p2[:,i]*p2[:,j])*area/det for i,j in IJ],1)
    out=np.zeros((len(p),6)); w=np.zeros(len(p))
    for k in range(3):
        w+=np.bincount(faces[:,k],area,len(p))
        for m in range(6): out[:,m]+=np.bincount(faces[:,k],v[:,m],len(p))
    return out/np.maximum(w,1e-12)[:,None]*area.sum()/(4*np.pi)
def one(job):
    h,x,method=job; H=load_head(h,x); moved,faces=read_surface(folder(h,x)/f"{method}.surf.gii")
    N=measure(moved,H.maps["middle"].astype(float),faces); q=read_surface(ref_sphere(x))[0]
    face,weight=Locator(moved,faces).find(q); known=sample(H.maps["cortex"].astype(float),faces,face,weight)>0.999
    # (one vertex of a spike must not decide)
    lim=np.percentile(np.trace(N[:,[0,1,2,1,3,4,2,4,5]].reshape(-1,3,3),axis1=1,axis2=2),99.5); t=N[:,0]+N[:,3]+N[:,5]; N=N*np.minimum(1,lim/np.maximum(t,1e-9))[:,None]
    return np.einsum("ijk,ij->ik",N[faces[face]],weight).astype(np.float32),known
if __name__=="__main__":
    if sys.argv[1]=="middle":
        for h in named(sys.argv[2:]):
            for x in HEMIS:
                if (folder(h,x)/"maps.npz").is_file():
                    H=load_head(h,x); write_surface(folder(h,x)/"middle.surf.gii",H.maps["middle"],H.faces,x,False)
    else:
        method,name=sys.argv[1:3]
        for x in HEMIS:
            tot=np.zeros((163842,6)); n=np.zeros(163842)
            with ProcessPoolExecutor(2) as pool:
                for N,known in pool.map(one,[(h,x,method) for h in STANDARD if h!="ds003354-04"]):
                    tot+=np.where(known[:,None],N,0); n+=known
            m=np.where(n[:,None]>15,tot/np.maximum(n,1)[:,None],0).astype("<f4"); m.tofile(WORK/"smriprep"/f"{x}.{name}.f32")
            q=on_sphere(read_surface(ref_sphere(x))[0],1.0); M=m[:,[0,1,2,1,3,4,2,4,5]].reshape(-1,3,3); k=n>15
            print(x,"trace",np.percentile((m[:,0]+m[:,3]+m[:,5])[k],[1,5,50,95,99]).round(2),"normal part",np.abs(np.einsum("ij,ijk,ik->i",q,M,q))[k].max().round(4),flush=True)
