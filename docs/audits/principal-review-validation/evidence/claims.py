from pathlib import Path as P
import subprocess as s
e=P(__file__).resolve().parent
lib=max(P('host/debug/build/chess-core').glob('*/out/libchess_core*.rlib'),key=lambda f:f.stat().st_mtime)
args=['--edition=2024',str(e/'claims.rs'),'--extern','chess_core='+str(lib),'-o','claims_validation.exe']
for p in sorted(set(x.parent for ext in ['*.rlib','*.dll'] for x in P('host/debug/build').rglob(ext))):args+=['-L','dependency='+str(p)]
P('validation.rsp').write_text('\n'.join(args),encoding='utf8')
s.run(['rustc','@validation.rsp'],check=True)
s.run([str(P('claims_validation.exe').resolve())],check=True)
