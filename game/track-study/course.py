"""Bake a continuous photograph-based orthographic plate around the game's surveyed 320 stations."""
from pathlib import Path
import numpy as np,cv2,json,math
from scipy.spatial import cKDTree
from PIL import Image,ImageDraw
T=np.array(json.load(open('circuit.json')),np.float32);TR=cKDTree(T);offset=np.array(json.load(open('lane-table.json'))['offsets'])
ground=lambda n:cv2.imread('detail/'+n+'.jpg')
rect=cv2.imread('rectified.jpg')
woods=ground('dijon-woodlot')[680:1760,30:1760]
field=ground('dijon-meadow')[40:560,70:850]
sand=ground('dijon-escape-road')[210:380,495:720]
trackTex=ground('dijon-escape-road')[485:514,295:415]
grass=ground('dijon-gravel-and-kerbs')[420:520,467:530]
X0,Y0,W,H,Q=-2080,-1730,4200,3400,1.15
SW,SH=round(W*Q),round(H*Q)
rng=np.random.default_rng(8239)
def st(a,b,x):
 t=np.clip((x-a)/(b-a),0,1);return t*t*(3-2*t)
def mix(a,b,w):return a+(b-a)*w[:,:,None]
def tex(im,x,y):
 return cv2.remap(im,np.ascontiguousarray(x,dtype='f'),np.ascontiguousarray(y,dtype='f'),cv2.INTER_LINEAR,borderMode=cv2.BORDER_REFLECT_101).astype('f')
def dseg(x,y):
 dist,idx=TR.query(np.stack((x,y),axis=-1),workers=2);cols=[]
 for i in [(idx-1)%320,idx]:
  a=T[i];v=T[(i+1)%320]-a;dx=x-a[...,0];dy=y-a[...,1];l=np.hypot(v[...,0],v[...,1]);u=np.clip((dx*v[...,0]+dy*v[...,1])/(l*l),0,1)
  cols.append(((dx-u*v[...,0])**2+(dy-u*v[...,1])**2,(i+u)%320,(-dx*v[...,1]+dy*v[...,0])/l))
 take=cols[0][0]<cols[1][0]
 return [np.where(take,cols[0][k],cols[1][k]).astype('f') for k in (1,2)]
def bump(s,c,w):return np.exp(-.5*(((s-c+160)%320-160)/w)**2)
def runoff(s,sign):
 a=np.zeros_like(s)+19
 for c,w,h,side in [(45,9,119,1),(77,7,81,1),(88,5,60,-1),(120,9,163,1),(156,9,86,1),(185,7,120,-1),(206,10,115,1),(251,13,138,1),(15,13,40,-1)]:
  a+=h*bump(s,c,w)*(sign==side)
 return a
def wall(s,sign):return 118+runoff(s,sign)+12*(1+np.sin((s+11)*(6*np.pi/320)))
def at(s,lat):
 s=np.asarray(s);i=np.floor(s).astype(int)%320;frac=s-np.floor(s);a=T[i];b=T[(i+1)%320];v=b-a;n=np.linalg.norm(v,axis=-1)
 return np.stack((a[...,0]+frac*v[...,0]-lat*v[...,1]/n,a[...,1]+frac*v[...,1]+lat*v[...,0]/n),axis=-1)
def regular_at(s,lat):
 s=np.asarray(s);i=np.floor(s).astype(int)%320;t=s-np.floor(s);a=T[i];b=T[(i+1)%320]
 ta=b-T[(i-1)%320];tb=T[(i+2)%320]-a
 direction=ta*(1-t[...,None])+tb*t[...,None];unit=direction/np.linalg.norm(direction,axis=-1)[...,None]
 return a+t[...,None]*(b-a)+np.stack((-unit[...,1]*lat,unit[...,0]*lat),axis=-1)
def branch(s):
 t=np.where(s<12,s+320,s)
 lane=np.interp((t%320)*4,np.arange(len(offset)),offset)
 outside=np.maximum(lane+27,89+91*st(258,284,t)*st(330,305,t))
 return lane-27,outside
def roadmask():
 mask=np.zeros((SH,SW),np.uint8);ss=np.arange(0,320,.10)
 cv2.fillPoly(mask,[pixels(regular_at(ss,-89)),pixels(regular_at(ss,89))],255,cv2.LINE_AA,shift=4)
 ss=np.arange(258,330.01,.08);inside,outside=branch(ss)
 poly=np.concatenate((regular_at(ss,inside),regular_at(ss,outside)[::-1]))
 cv2.fillPoly(mask,[pixels(poly)],255,cv2.LINE_AA,shift=4)
 return mask
def pixels(xy):return np.rint((np.array(xy)-[X0,Y0])*Q*16).astype('int32')
def cvline(im,xy,bgr,w=1):
 if len(xy)>1:cv2.polylines(im,[pixels(xy)],False,bgr,max(1,round(w*Q)),cv2.LINE_AA,shift=4)
def stripline(im,ss,lats,bgr,w=1):cvline(im,at(ss,lats),bgr,w)
def build():
 plate=np.zeros((SH,SW,3),np.uint8); asphalt=roadmask(); wetImage=np.zeros((SH//3+1,SW//3+1,3),np.uint8)
 for y0 in range(0,SH,112):
  nr=min(112,SH-y0);x,y=np.meshgrid(np.arange(SW,dtype='f')/Q+X0,(np.arange(nr,dtype='f')+y0)/Q+Y0)
  s,l=dseg(x,y);absL=np.abs(l);side=np.sign(l);width=runoff(s,side);wallD=wall(s,side)
  haze=2.5*np.sin(x/113+y/287)+1.9*np.cos(x/270-y/98)
  lawn=tex(field,.45*x+.12*y+360,.45*y-.12*x+100)
  lawn=(lawn-94)*1.18+[3,11,5]+94+haze[...,None]
  # Wide mowing swathes, with slight irregularity in the infield, retain the photographic grain.
  lawn+=(2.25*np.sin((.27*x+y)/63+ .19*np.sin(x/220)))[...,None]
  canopy=tex(woods,.47*x+.08*y+340,.47*y-.08*x+240)
  treeLine=wallD+80+65*np.sin(s*(8*np.pi/320))+45*np.sin(s*(22*np.pi/320))+38*np.sin(x/82+y/86)
  treeLine+=np.where(side<0,190+95*np.sin(s*(4*np.pi/320)),0)
  fine=11*np.sin(x/9)*np.cos(y/11)+9*np.cos((x+y)/16)
  forest=st(treeLine+fine,treeLine+fine+15,absL)
  base=mix(lawn,(canopy-88)*1.19+80,forest)
  # Perimeter access and marshal road, thinner than racing pavement.
  aux=st(11,7,abs(absL-wallD-22));service=tex(trackTex,.37*x,.37*y)*.85+8;base=mix(base,service,aux*.85*((side<0)|((s<253)&(s>15))))
  trapInner=100+4*np.sin(s*.16)
  trapOuter=trapInner+np.maximum(0,width-40)*.93
  trap=st(trapInner-.5,trapInner+.5,absL)*st(trapOuter+.5,trapOuter-.5,absL)*(width>40)
  gravel=tex(sand,.57*x+.08*y,.57*y-.08*x)
  gravel=(gravel-175)*.72+175+(.95*np.sin(s*22+absL/4.1)+haze*.55)[...,None]
  base=mix(base,gravel,trap)
  road=tex(trackTex,x*.62+y*.09,y*.62-x*.09);road=(road-np.mean(trackTex,axis=(0,1)))*.86+np.array([108,107,108])
  tread=np.exp(-((l-13*np.sin(s/11))/41)**2)
  road+=(haze*.5-11*tread+1.2*np.sin(l/7+s/25)+rng.normal(0,1.3,l.shape))[...,None]
  shoulder=st(98,94,absL)*st(33,72,width)
  base=mix(base,road+20,shoulder)

  lane=np.interp(s*4,np.arange(len(offset)),offset)
  # Union two continuous ribbons in the same survey. Interior pixels always use
  # exactly the parent pavement sample, including all the way through both forks.
  work=st(274,282,s)*st(313,305,s)
  pitLo,pitHi=branch(s)
  fork=(s>=258)|(s<=10)
  edgeDistance=np.minimum(absL-89,np.where(fork,np.maximum(pitLo-l,l-pitHi),1e4))
  roadCoverage=asphalt[y0:y0+nr]/255.
  rubber=0
  for center,line,sideR in [(43,-23,1),(117,10,1),(180,5,-1),(250,16,1),(274,-19,-1)]:
   strip=l-line-16*sideR*np.sin((s-center)/7)
   rubber+=bump(s,center-3,5.8)*(np.exp(-((strip-7)/4.8)**2)+np.exp(-((strip+7)/4.8)**2))
  road-=rubber[...,None]*5.5
  base=mix(base,road,roadCoverage)
  # A hard-edged, polygonal concrete forecourt abuts the fast lane. Its back
  # edge follows the service yard; no grass or access road crosses the doors.
  # A continuous forecourt toe follows the OUTSIDE of the branch, then
  # retreats from both throats to define the corners of the service yard.
  fx=[-903,-826,-776,-713,-641,-501,-344,-219,-146,-91,-49,70,180]
  fy=[919,838,799,790,805,814,821,821,801,788,803,855,922]
  apronFront=np.interp(x,fx,fy)
  # Join the slab precisely to the offset lane on its parallel stretch.
  toe=y-l+lane+23
  take=st(277,281,s)*st(313,304,s)
  yFront=apronFront+(toe-apronFront)*take
  leftEdge=x+906;rightEdge=180-x;backEdge=1410+.06*x-y
  edgePad=np.minimum(np.minimum(y-yFront,np.minimum(leftEdge,rightEdge)),backEdge)
  apron=st(-.49,.49,edgePad)*(1-roadCoverage)
  concrete=tex(sand,.56*x,.56*y)
  concrete=(concrete-np.mean(sand,axis=(0,1)))*.46+np.array([145,148,148])
  concrete+=(rng.normal(0,1.8,l.shape)+2.2*np.sin(x/51+y/140)+haze*.32)[...,None]
  base=mix(base,concrete,apron)
  # Use the actual roof silhouette, including each return of the architectural
  # shadow. Outside its footprint the apron remains one uninterrupted slab.
  u=(x+366)/3.68
  v=(y-901)/6.35+13
  photo=tex(rect,(u+240)/.18,(v+85)/.18)
  photo=(photo-102)*1.03+99
  shadowFront=np.interp(u,[-123,-121,-71,-70,105,108,115,118,127.8,129,135,136],[20.2,14.9,14.9,11.0,10.6,4.5,4.3,.3,.3,4.3,4.5,21])
  wing=np.minimum(np.minimum(u+122.4,134-u),v-shadowFront)
  # The paddock behind the garage has a surveyed concrete perimeter. Its
  # boundary falls on a painted yard edge rather than on the foreground apron.
  yard=np.minimum(np.minimum(u+144,143-u),v-40)
  photoMask=st(-.06,.06,np.maximum(wing,yard))*apron
  base=mix(base,photo,photoMask)
  # Lossless material lookup for the wet shader. It shares the dry ground polygon.
  # Texture channels store station, distance from a driven line and exposed pavement.
  openApron=apron*(1-photoMask)*(y<942)
  cov=np.minimum(1.,roadCoverage+openApron)
  edgeWear=np.minimum(np.abs(l-13*np.sin(s/11))/85,np.where(fork,np.abs(l-lane)/27,2))
  fieldMap=np.uint8(np.stack((cov,np.clip(edgeWear,0,1),s/320),axis=-1)*255)
  iy=np.arange(y0,y0+nr);take=(iy%3==0)
  wetImage[iy[take]//3,:fieldMap[:,::3].shape[1]]=fieldMap[take,::3]
  # Merge faded race-edge paint into the access mouth; no paint crosses a pit entry.
  # Surveyed fast-lane separator and a narrow drainage slot against the apron.
  separator=st(1.45,.35,abs(l-(lane+23)))*work
  base=mix(base,np.array([205,211,213])+haze[...,None],separator*.85)
  drain=st(1.8,.45,abs(l-(lane+33)))*work
  base=mix(base,np.array([79,82,83])+haze[...,None],drain*.77)
  plate[y0:y0+nr]=np.uint8(np.clip(base,0,255))
 cv2.imwrite('../thirty/build/surface-map.png',wetImage[:(SH+2)//3,:(SW+2)//3])
 return plate
def paint(im):
 ss=np.arange(0,320,.23)
 # Smooth, physically bounded paint curves follow the continuous asphalt edges.
 for side in [-1,1]:
  inside,outside=branch(ss)
  fork=(ss>=258)|(ss<=10)
  valid=np.ones(len(ss),bool) if side<0 else ~(fork&(inside<86.1))
  for ids in np.split(np.flatnonzero(valid),np.where(np.diff(np.flatnonzero(valid))>1)[0]+1):
   cvline(im,regular_at(ss[ids],side*85.7),(204,206,203),1.3)
 ssFork=np.arange(258,330,.06);inside,outside=branch(ssFork)
 for lateral,valid in [(inside+1.4,inside>85),(outside-3.3,(ssFork<278.25)|(ssFork>309.3))]:
  for ids in np.split(np.flatnonzero(valid),np.where(np.diff(np.flatnonzero(valid))>1)[0]+1):
   cvline(im,regular_at(ssFork[ids],lateral[ids]),(197,201,196),1.25)
 # Safety barriers, shadows, expansion joints and occasional fluorescent marshal openings.
 for side in [-1,1]:
  valid=np.ones(len(ss),bool) if side<0 else ((ss>13)&(ss<257))
  ranges=np.split(np.where(valid)[0],np.where(np.diff(np.where(valid)[0])>1)[0]+1)
  for ids in ranges:
   seg=ss[ids];l=wall(seg,side)*side;p=at(seg,l)
   cvline(im,p+[0,2.9],(62,67,66),4.0);cvline(im,p,(137,142,140),2.6);cvline(im,p+[-.6,-.5],(187,190,185),1.15)
   for s0 in seg[::9]:cvline(im,at([s0,s0],side*wall(s0,side)+np.array([-2.4,2.4])),(92,97,96),1.0)
 # Painted kerbs only on actual kerb segments from the racing simulation.
 tan=np.roll(T,-1,axis=0)-np.roll(T,1,axis=0);ang=np.arctan2(tan[:,1],tan[:,0]);d=np.roll(ang,-2)-np.roll(ang,2);k=np.arctan2(np.sin(d),np.cos(d))/(4*20.12)
 for i in range(320):
  sides=set()
  if abs(k[i])>.0017:sides.add(int(np.sign(k[i])))
  if abs(k[(i-5)%320])>.0023:sides.add(-int(np.sign(k[(i-5)%320])))
  for side in sides:
   if side==1 and 259<i<320:continue
   for j in range(3):
    a=i+j/3;b=a+1/3;outer=96;inner=88.3
    quad=[at(a,inner*side),at(b,inner*side),at(b,outer*side),at(a,outer*side)]
    c=(98,102,163) if (i*3+j)%2 else (190,192,184);cv2.fillPoly(im,[pixels(quad)],c,cv2.LINE_AA,shift=4)
    for z in [0,.5]:
     stn=a+z/3;cvline(im,[at(stn,90*side),at(stn,95.5*side)],tuple(int(t*.84) for t in c),.8)
 # Pit wall follows the straight, with crew-side islands, paint noses and marshal stations.
 seg=np.arange(280.3,307.8,.12);p=at(seg,107.)
 cvline(im,p+[1.8,5.3],(69,70,72),8);cvline(im,p,(135,137,138),6);cvline(im,p+[-.4,-1.5],(209,207,199),2.4)
 for s0 in np.arange(280.6,307.7,1.35):cvline(im,[at(s0,104),at(s0,109.6)],(117,119,116),1.15)
 for a,b in [(277.7,280.2),(307.9,310.1)]:
  for s0 in np.arange(a,b,.42):
   frac=(s0-a)/(b-a);leng=9.8*(frac if a<280 else 1-frac)+1
   cvline(im,[at(s0,103),at(s0+.20,103+leng)],(183,186,180),1.5)
 # Grid slots and the timing stripe are scaled as paint on the ground.
 for j in range(12):
  s0=318-j*2.43;l=-29 if j%2 else 29;cvline(im,[at(s0-.54,l-12),at(s0,l-12),at(s0,l+12),at(s0-.54,l+12)],(187,191,188),1.05)
 cvline(im,[at(0,-85),at(0,85)],(197,200,196),2.2)
 for s0,lat in json.load(open('lane-table.json'))['stalls']:
  c=(160,190,200)
  for sign in [-1,1]:
   cvline(im,[at(s0-1.20,lat+sign*12.6),at(s0+.98,lat+sign*12.6),at(s0+.98,lat+sign*7.8)],c,1.4)
  cvline(im,[at(s0+.35,lat-7),at(s0+.35,lat+7)],(165,168,162),1.0)
 return im
if __name__=='__main__':
 im=paint(build());out=Path('../thirty/build');out.mkdir(exist_ok=True)
 cv2.imwrite(str(out/'circuit-aerial.webp'),im,[cv2.IMWRITE_WEBP_QUALITY,91]);cv2.imwrite('course-overview.jpg',cv2.resize(im,(1210,980)))
 p=at(293,166);px=((p-[X0,Y0])*Q).astype(int);patch=im[px[1]-330:px[1]+450,px[0]-800:px[0]+900];cv2.imwrite('course-pit.jpg',cv2.resize(patch,(1100,505)))
 print('Plate',im.shape,'size', (out/'circuit-aerial.webp').stat().st_size)
