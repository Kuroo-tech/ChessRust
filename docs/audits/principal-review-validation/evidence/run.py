import subprocess as s, pathlib as p,sys,time,os,shutil,json
e=p.Path(__file__).resolve().parent
w=p.Path(sys.argv[1])
if 'copy' in sys.argv:
 for name in s.check_output(['git','ls-files'],text=True).splitlines():
  if name.startswith('evidence/'):continue
  (w/name).parent.mkdir(parents=True,exist_ok=True)
  shutil.copyfile(name,w/name)
os.chdir(w)
os.environ.update(CARGO_NET_OFFLINE='true',CARGO_BUILD_JOBS='6')
for line in sys.argv[2:]:
 if line=='copy':continue
 tag,cmd=line.split('=',1)
 t=time.time()
 r=s.run(cmd,capture_output=True)
 out=(r.stdout+r.stderr).decode(errors='replace').replace(str(w),'<scratch>').replace(os.environ['USERPROFILE'],'<home>')
 (e/(tag+'.log')).write_text(out,encoding='utf8')
 with open(e/'runs.ndjson','a') as f:print(json.dumps([tag,cmd,r.returncode,round(time.time()-t,2)]),file=f)
