from pathlib import Path as P
import subprocess as s,hashlib,json,tomllib,sys
w=P(sys.argv[1])
e=P(__file__).resolve().parent
d=e.parents[1]/'principal-review'
print('git',s.check_output(['git','rev-parse','HEAD'],text=True).strip())
for p in sorted((w/'dist').glob('*')):
 if p.is_file():
  h=hashlib.sha256(p.read_bytes()).hexdigest();print(p.name,h)
  if p.suffix=='.wasm':assert h in (d/'evidence/bundle.log').read_text()
print('server debug',hashlib.sha256((w/'host/debug/chess-server.exe').read_bytes()).hexdigest())
allpk=set()
for name in ['Cargo.toml','src-tauri/Cargo.toml']:
 result=s.run(['cargo','metadata','--format-version','1','--locked','--offline','--manifest-path',name],cwd=w,capture_output=True)
 print(name,'cargo metadata exit',result.returncode)
 if not result.returncode:
  pk={(p['name'],p['version']) for p in json.loads(result.stdout)['packages'] if p['source']}
  print('resolved external',len(pk));allpk.update(pk)
 else:print(result.stderr.decode(errors='ignore').splitlines()[0][:100])
print('available metadata union',len(allpk))
for mode in ['healthy','persistent_failure']:
 pending=list(range(1,66))
 for t in range(3):
  batch=pending[:32]
  if mode=='healthy':pending=pending[32:]
  print('model only',mode,t,'oldest',batch[:1],'last',batch[-1:],'remaining',len(pending))
print('model assumes FIFO ordered unique due times, no external commands, fixed 32 permanent failures in second case')
