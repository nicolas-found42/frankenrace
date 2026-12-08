precision highp float;
uniform sampler2D surfaceMap;
uniform vec3 sectorA,sectorB;
uniform float lighting;
varying vec2 uv;
float hash(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float noiseAt(vec2 p){vec2 cell=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(cell),hash(cell+vec2(1.,0.)),f.x),mix(hash(cell+vec2(0.,1.)),hash(cell+vec2(1.)),f.x),f.y);}
void main(){
 vec3 survey=texture2D(surfaceMap,uv).rgb;
 float i=floor(survey.r*6.);
 float water=i<1.?sectorA.x:i<2.?sectorA.y:i<3.?sectorA.z:i<4.?sectorB.x:i<5.?sectorB.y:sectorB.z;
 vec2 world=uv*vec2(4200.,3400.)-vec2(2080.,1730.);
 float basin=noiseAt(world*vec2(.014,.029));
 float skin=noiseAt(world*vec2(.032,.18));
 float pool=smoothstep(.39,.77,.52*basin+.25*skin+.30*survey.g);
 vec3 reflectedSky=mix(vec3(.49,.55,.58),vec3(.11,.18,.25),lighting);
 vec3 colour=mix(vec3(.035,.055,.061),reflectedSky,(.13+.74*pool)*(.48+.24*survey.g));
 float grain=noiseAt(world*vec2(.11,.56));
 float post=abs(fract((world.x+742.)/94.)-.5)*94.;
 float patch=exp(-post*post/(39.+61.*skin))*exp(-pow((world.y-806.)/110.,2.));
 float garages=smoothstep(-843.,-724.,world.x)*(1.-smoothstep(-213.,-111.,world.x));
 float lamp=patch*garages*(.17+.52*skin+.31*grain)*lighting;
 colour+=vec3(.93,.76,.45)*lamp;
 float alpha=survey.b*water*(.32+.26*pool+.24*lamp);
 gl_FragColor=vec4(colour,alpha);
}
