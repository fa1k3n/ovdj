import sys,os; os.chdir(os.path.expanduser("~/.cache/ovdj-764")); sys.path.insert(0,".")
import oled,segno,numpy as np,cv2
p,art=oled.p,oled.art
def img(c): return cv2.resize(np.frombuffer(bytes(c.dots),np.uint8).reshape(64,256)*17,None,fx=3,fy=3,interpolation=cv2.INTER_NEAREST)
def ready(w,b,f): return p.paint(art,{"kind":"ready","word":w,"foot":f,**({"big":b} if b else {})},99)
def qr(text,c):
    m=[bytes(r) for r in segno.make(text,error="l",micro=False).matrix]; n=len(m); o=(64-2*n)//2; c.box(0,0,64,64,15)
    for y in range(n):
        for x in range(n):
            if m[y][x]: c.box(o+2*x,o+2*y,o+2*x+2,o+2*y+2,0)
    return c
pair=qr("HTTP://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC",ready("Pair a phone","482 913","Scan, or type the PIN"))
def status(rows):
    c=p.Canvas(art)
    for i,(a,b) in enumerate(rows):
        c.text(0,13+i*16,a,"Medium13",8); x=92
        for k,part in enumerate(b.split("°")):
            if k:
                y=13+i*16-10
                for dx,dy in ((1,0),(2,0),(0,1),(3,1),(0,2),(3,2),(1,3),(2,3)): c.box(x+dx,y+dy,x+dx+1,y+dy+1,15)
                x+=6
            c.text(x,13+i*16,part,"Medium15",15); x+=art.wide("Medium15",part)
        assert art.wide("Medium15",b)<=164,(b,art.wide("Medium15",b))
    return c
st=status([("Temperature","52 °C, good"),("Wi-Fi","OV DJ, its own"),("Devices","3"),("Sound card","Works")])
sv=status([("Temperatur","71 °C, för varmt"),("Wi-Fi","Norrvik Ishall, 62 %"),("Enheter","3"),("Ljudkort","Saknas")])
song=p.paint(art,{"kind":"song","title":"Red light","artist":"OV DJ","at":12,"length":31,"clip":None,"foot":"ovdj.local   ·   3 devices"},1,((.6,.7),(.55,.66)))
q=p.paint(art,p.asks({"playing":True})[0],99)
got=qr("X"*0 or "HTTP://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC",ready("a","b","c")); got=p.paint(art,p.notice("ok","iPhone is in","Press for the next one"),99)
rows=[("MAIN: as today",song),("PAIR: after a press",pair),("STATUS: after one more press",st),("A phone has used the code: 4 s, then Main",got),("Held for 3 s: asks",q),("Status in Swedish, with faults",sv)]
W=768; out=np.full((3*250,2*W+90,3),245,np.uint8)
for i,(t,c) in enumerate(rows):
    x,y=30+(i%2)*(W+30),(i//2)*250+38; cv2.putText(out,t,(x,y-10),cv2.FONT_HERSHEY_SIMPLEX,.65,(60,60,60),1,cv2.LINE_AA); out[y:y+192,x:x+W]=img(c)[...,None]
cv2.imwrite(os.path.expanduser("~/Projects/rinkdj-764m/design/ux/764-display-pages.png"),out)
