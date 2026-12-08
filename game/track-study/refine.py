"""Surface wear, pit furniture and garage thresholds at the first visual review."""
from course import *
def refine(im):
 # Repairs follow the longitudinal paving runs. Sparse cuts stop inside each lane.
 for k in [7,26,55,88,111,129,146,167,197,227,247,261,282,310]:
  a=k+.15;lat=((k*23)%91)-45
  ss=np.arange(a,a+3.2,.18)
  stripline(im,ss,lat+.7*np.sin(ss*4),(90,91,92),.65)
  cvline(im,[at(a+3.1,lat),at(a+3.0,lat+8)],(94,94,95),.75)
 for s0 in np.arange(281,307,.74):
  cvline(im,[at(s0,183.3),at(s0+.01,185.9)],(99,104,104),.85)
 for s0 in np.arange(282,307,1.34):
  cvline(im,[at(s0,186),at(s0+.04,239)],(133,137,137),.7)
 # Low pit-wall stations are on the crew side of the barrier, clear of the fast lane.
 for s0 in [282,287.3,293.1,299,304.5]:
  def quad(a,b,lo,hi,c):
   cv2.fillPoly(im,[pixels([at(a,lo),at(b,lo),at(b,hi),at(a,hi)])],c,cv2.LINE_AA,shift=4)
  quad(s0-.30,s0+.64,110.5,123.5,(80,83,83));quad(s0-.39,s0+.54,109,120.5,(143,149,151))
  cvline(im,[at(s0-.38,109),at(s0+.54,109)],(208,210,203),1.35)
  cvline(im,[at(s0-.35,115.5),at(s0+.53,115.5)],(113,120,121),.9)
 return im
if __name__=='__main__':
 im=refine(paint(build()));out=Path('../thirty/build')
 cv2.imwrite(str(out/'circuit-aerial.webp'),im,[cv2.IMWRITE_WEBP_QUALITY,92])
 import lights
 lights.im=im;lights.write()
