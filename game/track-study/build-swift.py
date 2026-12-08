from pathlib import Path
import subprocess,re
def cmd(*a):subprocess.run(a,check=True)
cmd('swiftc','-O','-whole-module-optimization','-emit-ir','src/Lane.swift','-o','build/lane.ll')
text=Path('build/lane.ll').read_text(); funcs=re.findall(r'^define .*?^\}',text,re.M|re.S)
src='\n'.join(x for x in funcs if '@main(' not in x).replace('swiftcc ','').replace(' #0','').replace(' #1','').replace(' #2','')
Path('build/lane-portable.ll').write_text(src)
cmd('/opt/homebrew/opt/llvm/bin/clang','--target=wasm32','-O2','-nostdlib','-Wl,--no-entry','-Wl,--export=laneOffset','-Wl,--export=serviceOffset','-Wl,--export=stallStation','build/lane-portable.ll','-o','build/lane.wasm')
