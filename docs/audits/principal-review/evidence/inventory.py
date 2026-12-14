from pathlib import Path as P
import json,subprocess as s,re,hashlib,collections
d=P(__file__).resolve().parents[1]
def git(*args):return s.check_output(['git',*args]).decode().splitlines()
def sha(b):return hashlib.sha256(b).hexdigest()
files={}
for n in git('ls-files','--cached','--others','--exclude-standard'):
 if n.startswith('docs/audits/'):continue
 p=P(n);b=p.read_bytes()
 group='prior' if n.startswith('evidence/') else 'generated' if n.startswith(('src-tauri/gen/','src-tauri/permissions/')) else 'asset' if p.suffix in ['.png','.ico','.svg','.webp','.woff2'] else 'lock' if p.suffix=='.lock' else n.split('/')[0] if '/' in n else 'root'
 r=files[n]=dict(group=group,bytes=len(b),sha256=sha(b),review='inventory')
 if group not in ['prior','asset']:
  t=b.decode(errors='replace');r.update(lines=len(t.splitlines()),review='scan')
  if n.endswith('.rs'):
   r['signals']={k:len(re.findall(k,t)) for k in ['unsafe','clone\\(','unwrap\\(','expect\\(','Mutex','Arc<','async fn','forget\\(','panic!']}
   r['functions']=re.findall(r'\bfn (\w+)',t)
receipts={}
for p in P('evidence').glob('task_*/result.json'):
 a=json.loads(p.read_bytes());art=a.get('artifacts',[]);scope=a['source_identity'].get('scope_paths',[])
 receipts[p.parent.name]=dict(status=a['status'],count=len(art),missing_scope=[n for n in scope if not P(n).exists()],bad=[v['path'] for v in art if not P(v['path']).is_file() or sha(P(v['path']).read_bytes())!=v['sha256']])
out=dict(head=git('rev-parse','HEAD')[0],branch=git('branch','--show-current')[0],groups=collections.Counter(x['group'] for x in files.values()),files=files,receipts=receipts)
(d/'coverage.json').write_text(json.dumps(out,ensure_ascii=False,indent=1),encoding='utf8')
print(out['groups'])
print([(k,v['status'],len(v['bad']),len(v['missing_scope'])) for k,v in receipts.items()])
for l,n in sorted(((r['lines'],n) for n,r in files.items() if n.endswith(('.rs','.css'))),reverse=True)[:15]:print(l,n)
