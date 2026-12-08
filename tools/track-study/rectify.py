from PIL import Image,ImageDraw
import cv2,numpy as np,math
src=cv2.imread('detail/dijon-pit-building.jpg')
# Resample a strip in track-aligned coordinates. u and v are measured in metres.
m=485/840;scale=src.shape[0]/485; theta=math.radians(-45.0);e=np.array([math.cos(theta),math.sin(theta)]);n=np.array([-e[1],e[0]])
W=2700;H=1250;px=.18;u0=-240;v0=-85;u,v=np.meshgrid(np.arange(W,dtype=np.float32)*px+u0,np.arange(H,dtype=np.float32)*px+v0)
x=src.shape[1]*.5+scale*(u*e[0]+v*n[0]);y=src.shape[0]*.5+scale*(u*e[1]+v*n[1]);im=cv2.remap(src,x.astype('f'),y.astype('f'),cv2.INTER_CUBIC,borderMode=cv2.BORDER_REFLECT_101);cv2.imwrite('rectified.jpg',im,[cv2.IMWRITE_JPEG_QUALITY,96])
out=Image.fromarray(cv2.cvtColor(im,cv2.COLOR_BGR2RGB));out.thumbnail((1200,600));d=ImageDraw.Draw(out)
for a in range(-240,241,20):
 x=int((a-u0)/px*out.width/W);d.line((x,0,x,out.height),fill='#816971');d.text((x+1,1),str(a))
for b in range(-80,140,10):
 y=int((b-v0)/px*out.height/W);d.line((0,y,out.width,y),fill='#876d69');d.text((2,y),str(b))
out.save('rectified-grid.jpg')
