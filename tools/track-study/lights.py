"""Local illumination for the fictional circuit, baked into registered aerial plates."""
from course import *
out=Path('../thirty/build')
im=cv2.imread(str(out/'circuit-aerial.webp'))
def write():
 night=np.empty_like(im);dusk=np.empty_like(im)
 lamps=[]
 for j,s in enumerate(np.arange(2.7,274,16.3)):
  side=1 if j%3 else -1
  pole=at(s,side*(wall(s,side)+5)); aim=at(s+.8,side*20);lamps.append((pole,aim,91,0.78, j%3==1))
 for s in np.arange(281.1,308,4.65):
  lamps.append((at(s,243),at(s-.4,193),54,1.33,True))
 for s in np.arange(279,311,8.6):
  lamps.append((at(s,110),at(s+.2,88),57,.85,False))
 for m in range(-820,400,203):lamps.append((np.array([m,1163.]),np.array([m+12,1210.]),79,.82,True))
 for y0 in range(0,SH,96):
  n=min(96,SH-y0);x,y=np.meshgrid(np.arange(SW,dtype='f')/Q+X0,(np.arange(n,dtype='f')+y0)/Q+Y0)
  cool=np.zeros_like(x);warm=cool.copy();star=cool.copy()
  for pole,aim,spread,power,amber in lamps:
   if min(abs(y[0,0]-aim[1]),abs(y[-1,0]-aim[1]))>spread*4+96:continue
   lo=max(0,int((aim[0]-spread*3.9-X0)*Q));hi=min(SW,int((aim[0]+spread*3.9-X0)*Q))
   if hi<=lo:continue
   dx=x[:,lo:hi]-aim[0];dy=y[:,lo:hi]-aim[1];r=(dx*dx+1.2*dy*dy)/(spread*spread)
   (warm if amber else cool)[:,lo:hi]+=np.exp(-.62*r)*power
   r=(x[:,lo:hi]-pole[0])**2+(y[:,lo:hi]-pole[1])**2;star[:,lo:hi]+=np.exp(-r/5)*153+np.exp(-r/42)*21
  plate=im[y0:y0+n].astype('f'); lum=np.mean(plate,axis=2)
  # Ambient skylight remains on pale lines and roofs, lamps illuminate local material colour.
  night[y0:y0+n]=np.clip(plate*np.array([.191,.132,.101])+[8,5,4]+(plate*.72+4)*(cool[...,None]*[1,.94,.88]+warm[...,None]*[.69,.86,1.05])+star[...,None]*[.85,.98,1.],0,255)
  dusk[y0:y0+n]=np.clip(plate*[.63,.55,.53]+[11,6,8]+plate*(cool[...,None]*[.21,.19,.18]+warm[...,None]*[.12,.21,.32])+star[...,None]*.55,0,255)
 for name,a in [('night',night),('dusk',dusk)]:
  cv2.imwrite(str(out/('circuit-'+name+'.webp')),a,[cv2.IMWRITE_WEBP_QUALITY,87]);cv2.imwrite('light-'+name+'.jpg',cv2.resize(a,(604,490)))
if __name__=='__main__':write()
