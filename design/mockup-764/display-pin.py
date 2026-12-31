import sys; sys.argv=["x"]; import os; os.chdir(os.path.expanduser("~/.cache/ovdj-764")); sys.path.insert(0,".")
import oled,segno,numpy as np,cv2
p,art=oled.p,oled.art; now=dict(engine={"screens":0,"asking":True,"playing":None,"sound":True,"game":False},waited=0,update=None,card=True,addresses=["10.42.0.1"],wifi=None,pin="482913",network={})
try: page,_=p.says(now); print(page)
except Exception as e: print("says",repr(e)); page={"kind":"ready","word":"New device","big":"482 913","foot":"Type this PIN on it"}
def draw(text):
    m=[bytes(r) for r in segno.make(text,error="l",micro=False).matrix]; n=len(m); o=(64-2*n)//2
    c=p.paint(art,page,99); c.box(0,0,64,64,15)
    for y in range(n):
        for x in range(n):
            if m[y][x]: c.box(o+2*x,o+2*y,o+2*x+2,o+2*y+2,0)
    return np.frombuffer(bytes(c.dots),np.uint8).reshape(64,256)*17
det=cv2.QRCodeDetector()
for t in ("HTTP://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC","HTTPS://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC"):
    a=draw(t); S=10; big=np.zeros((640,2560),np.uint8)
    for y in range(64):
        for x in range(256): big[y*S:y*S+9,x*S:x*S+9]=a[y,x]
    big=cv2.copyMakeBorder(big,300,300,300,300,cv2.BORDER_CONSTANT,value=6); rng=np.random.default_rng(1); out=[]
    for px in (2,3,4,6,8):
        ok=0
        for i in range(20):
            h,w=big.shape; j=rng.uniform(-.04,.04,(4,2))*h; src=np.float32([[0,0],[w,0],[w,h],[0,h]]); im=cv2.warpPerspective(big,cv2.getPerspectiveTransform(src,np.float32(src+j)),(w,h)); f=px/(2*S)
            im=cv2.resize(cv2.GaussianBlur(im,(0,0),.45/f),None,fx=f,fy=f,interpolation=cv2.INTER_AREA); im=np.clip(im+rng.normal(0,10,im.shape),0,255).astype(np.uint8)
            im=cv2.resize(im,None,fx=max(1,6/px),fy=max(1,6/px),interpolation=cv2.INTER_CUBIC); ok+=det.detectAndDecode(im)[0]==t
        out.append(ok)
    print(t,out)
a=draw("HTTP://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC"); cv2.imwrite(os.path.expanduser("~/Projects/rinkdj-764m/design/ux/764-display-pin.png"),cv2.resize(a,None,fx=4,fy=4,interpolation=cv2.INTER_NEAREST))
