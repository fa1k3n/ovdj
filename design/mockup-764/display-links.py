import sys,os; os.chdir(os.path.expanduser("~/.cache/ovdj-764")); sys.path.insert(0,".")
exec(open("pages.py").read().split('st=status(')[0])
G=dict(cable=["...#####...","...#...#...","...#...#...",".#########.",".#.#.#.#.#.",".#.#.#.#.#.",".#.......#.",".#.......#.",".#########.","...........","..........."][:9],
 own=[".#.......#.","#..#...#..#","#.#..#..#.#","#.#.###.#.#","#.#..#..#.#","#..#.#.#..#",".#...#...#.",".....#.....","...#####..."],
 globe=["...###...",".##.#.##.",".#..#..#.","#########","#..#.#..#","#########",".#..#..#.",".##.#.##.","...###..."])
def glyph(c,name,x,y,grey=11):
    for r,l in enumerate(G[name]):
        for k,v in enumerate(l):
            if v=="#": c.box(x+k,y+r,x+k+1,y+r+1,grey)
    return len(G[name][0])
def bars(c,n,x,y,grey=11):
    for i,h in enumerate((3,5,7,9)): c.box(x+i*3,y+9-h,x+i*3+2,y+9,grey if i<n else 3)
    return 11
def struck(c,x,y):
    for k in range(11): 
        for dx,g in ((-1,0),(1,0),(0,15)):
            px=x+k+dx; c.box(px,y+9-k,px+1,y+10-k,g)
def links(c,right,y,what):
    """what: [(kind, bars or None, internet, lost)], drawn from the right"""
    w=[(11+(11 if i else 0)) for *_,i,l in what]; x=right-sum(w)-9*(len(w)-1)
    for (k,n,i,l),wide in zip(what,w):
        bars(c,4 if l else n,x,y,6 if l else 11) if k=="venue" else glyph(c,k,x,y)
        if l: struck(c,x,y)
        if i: glyph(c,"globe",x+13,y,15)
        x+=wide+9
    return c
def song(foot): return p.paint(art,{"kind":"song","title":"Red light","artist":"OV DJ","at":12,"length":31,"clip":None,"foot":foot},1,((.6,.7),(.55,.66)))
S=lambda what,foot="ovdj.local   ·   3 devices": links(song(foot),220,51,what)
def stat(rows,dev):
    c=p.Canvas(art)
    for i,(a,b,n) in enumerate(rows):
        y=13+i*16; c.text(0,y,a,"Medium13",8); x=92
        if n is not None: bars(c,n,x,y-9,15); x+=16
        for k,part in enumerate(b.split("°")):
            if k:
                yy=y-10
                for dx,dy in ((1,0),(2,0),(0,1),(3,1),(0,2),(3,2),(1,3),(2,3)): c.box(x+dx,yy+dy,x+dx+1,yy+dy+1,15)
                x+=6
            c.text(x,y,part,"Medium15",15); x+=art.wide("Medium15",part)
        assert x<=256,(b,x)
        if i==3: assert x+8<256-art.wide("Medium13",dev); c.text(255,y,dev,"Medium13",8,right=True)
    return c
rows=[("MAIN: its own Wi-Fi, no internet",S([("own",None,False,False)])),
 ("MAIN: cable with the internet, and its own Wi-Fi",S([("cable",None,True,False),("own",None,False,False)])),
 ("MAIN: the venue's Wi-Fi, with the internet",S([("venue",3,True,False)])),
 ("MAIN: cable, and the venue's Wi-Fi with the internet",S([("cable",None,False,False),("venue",2,True,False)])),
 ("MAIN: the venue's Wi-Fi is lost",S([("venue",0,False,True)])),
 ("MAIN when nothing plays",links(p.paint(art,{"kind":"ready","word":"Ready","foot":"192.168.7.31"},99),254,51,[("cable",None,True,False),("own",None,False,False)])),
 ("STATUS: cable, and the venue's Wi-Fi",stat([("Temperature","52 °C, good",None),("Wi-Fi","Norrvik Ishall",3),("Internet","Cable",None),("Sound card","Works",None)],"3 devices")),
 ("STATUS in Swedish",stat([("Temperatur","52 °C, bra",None),("Wi-Fi","Norrvik Ishall",3),("Internet","Kabel",None),("Ljudkort","Fungerar",None)],"3 enheter")),
 ("STATUS: its own Wi-Fi",stat([("Temperature","52 °C, good",None),("Wi-Fi","OV DJ, its own",None),("Internet","None",None),("Sound card","Works",None)],"1 device")),
 ("STATUS in Swedish, with faults",stat([("Temperatur","71 °C, för varmt",None),("Wi-Fi","Norrvik, borta",0),("Internet","Inget",None),("Ljudkort","Saknas",None)],"0 enheter"))]
W=768; n=(len(rows)+1)//2; out=np.full((n*250,2*W+90,3),245,np.uint8)
for i,(t,c) in enumerate(rows):
    x,y=30+(i%2)*(W+30),(i//2)*250+38; cv2.putText(out,t,(x,y-10),cv2.FONT_HERSHEY_SIMPLEX,.65,(60,60,60),1,cv2.LINE_AA); out[y:y+192,x:x+W]=img(c)[...,None]
cv2.imwrite(os.path.expanduser("~/Projects/rinkdj-764m/design/ux/764-display-links.png"),out)
