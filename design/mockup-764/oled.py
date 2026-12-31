import importlib.util, importlib.machinery, os, sys, segno, numpy as np, cv2
from PIL import Image
R=os.path.expanduser("~/Projects/rinkdj-764m"); H=R+"/packaging/kit/hardware/"
sys.dont_write_bytecode=True
l=importlib.machinery.SourceFileLoader("panel",H+"ovdj-panel"); s=importlib.util.spec_from_loader("panel",l); p=importlib.util.module_from_spec(s); l.exec_module(p)
art=p.Art(H+"panel.art")
def wifi(n,w):
    e=lambda t:"".join("\\"+c if c in '\\;,:"' else c for c in t)
    return f"WIFI:T:WPA;S:{e(n)};P:{e(w)};;"
def page(name,pw,grey=15):
    q=segno.make(wifi(name,pw),error="l",micro=False,boost_error=True); m=[bytes(r) for r in q.matrix]; n=len(m); k=64//n
    c=p.paint(art,{"kind":"ready","word":name,"big":pw,"foot":"Password for the Wi-Fi"},99)
    if k>=2:
        c.box(0,0,64,64,grey); o=(64-n*k)//2
        for y in range(n):
            for x in range(n):
                if m[y][x]: c.box(o+x*k,o+y*k,o+x*k+k,o+y*k+k,0)
    return q,k,np.frombuffer(bytes(c.dots),np.uint8).reshape(64,256)*17
if __name__=="__main__":
    det=cv2.QRCodeDetector()
    for name,pw in (("OV DJ","kwmfr-tbqzd-hnxya"),("Norrvik Ishall DJ","kwmfr-tbqzd-hnxya"),("Norrvik Ishall musik","kwmfr-tbqzd-hnxya"),("OV DJ","a password of my own that is long")):
        q,k,a=page(name,pw); t=wifi(name,pw); print(repr(name),len(t),"bytes, version",q.designator,len(q.matrix),"modules,",k,"dots each")
        if k<2: continue
        S=10; big=np.zeros((640,2560),np.uint8)
        for y in range(64):
            for x in range(256): big[y*S:y*S+9,x*S:x*S+9]=a[y,x]     # a gap between the dots
        big=cv2.copyMakeBorder(big,300,300,300,300,cv2.BORDER_CONSTANT,value=6)
        rng=np.random.default_rng(1)
        for px in (2,3,4,6,8):       # camera pixels per module
            ok=0
            for i in range(20):
                h,w=big.shape; j=rng.uniform(-.04,.04,(4,2))*h
                src=np.float32([[0,0],[w,0],[w,h],[0,h]]); M=cv2.getPerspectiveTransform(src,np.float32(src+j))
                f=px/(k*S); im=cv2.warpPerspective(big,M,(w,h)); im=cv2.resize(cv2.GaussianBlur(im,(0,0),.45/f),None,fx=f,fy=f,interpolation=cv2.INTER_AREA)
                im=np.clip(im+rng.normal(0,10,im.shape),0,255).astype(np.uint8)
                im=cv2.resize(im,None,fx=max(1,6/px),fy=max(1,6/px),interpolation=cv2.INTER_CUBIC)
                ok+=det.detectAndDecode(im)[0]==t
            print("   ",px,"camera pixels a module:",ok,"of 20")
    cv2.imwrite("oled.png",page("OV DJ","kwmfr-tbqzd-hnxya")[2])
