from pathlib import Path as P
import hashlib,json,subprocess,sys,collections,base64,re,tomllib
from playwright.sync_api import sync_playwright
e=P(__file__).resolve().parent
v=e.parent
d=v.with_name('principal-review')
w=P(sys.argv[1])
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def git(*a):return subprocess.check_output(['git',*a],text=True).splitlines()
orig=json.loads((d/'coverage.json').read_bytes())
assert git('rev-parse','HEAD')==[orig['head']]
manifest={n:h for h,n in (l.split('  ',1) for l in (d/'SHA256SUMS').read_text().splitlines())}
archive={}
for p in sorted(d.rglob('*')):
 if not p.is_file():continue
 n=p.relative_to(d).as_posix()
 assert n=='SHA256SUMS' or sha(p)==manifest[n]
 x=archive[n]=dict(hash=sha(p))
 if p.suffix!='.png':
  lines=p.read_text(encoding='utf-8-sig').splitlines()
  x.update(lines=len(lines),sections=[l for l in lines if l.startswith('#')][:25],alerts=sum(bool(re.search(r'error|fail|blocked|not verified',l,re.I)) for l in lines))
assert len(archive)==121
names=git('ls-files','--cached','--others','--exclude-standard')
assert set(orig['files'])=={n for n in names if not n.startswith('docs/audits/')}
counts=collections.Counter();sub=collections.Counter()
for n,r in orig['files'].items():
 assert sha(P(n))==r['sha256'],n
 if not n.startswith(('evidence/','src-tauri/gen/','src-tauri/permissions/')):assert sha(w/n)==r['sha256'],n
 if n.startswith('evidence/'):k='historical'
 elif n.startswith(('src-tauri/gen/','src-tauri/permissions/')):k='generated'
 elif n.endswith('.lock'):k='third-party lock'
 elif n.endswith('.md') or n=='LICENSE' or n.startswith(('TASKS/','SCHEMAS/','CONTRACTS/')):k='docs/spec'
 elif '/tests/' in n or '/examples/' in n or n.startswith(('scripts/','tools/','tests/')) or n.endswith(('task1-worker.rs','/native/tests.rs')):k='tests/fixtures/tooling'
 elif n.startswith(('assets/','src-tauri/icons/')) and not n.endswith('.css'):k='assets'
 elif n.endswith(('.rs','.js','.html','.css','.sql','.psql')) and n!='src-tauri/build.rs':k='production'
 else:k='config/build'
 r['class']=k;counts[k]+=1
 if k=='production':
  sub[(n.split('/')[1] if n.startswith('crates/') else 'shell' if n.startswith('src-tauri') else 'web',r['review'])]+=1
for a in json.loads((d/'evidence/bundle.log').read_bytes())['full']['files']:assert sha(w/'pwatest/site'/a['name'])==a['sha256']
orig.update(counts=counts,archive=archive,classes_without_files=['vendored','build artifacts'],production_breakdown={str(k):v for k,v in sub.items()})
(v/'coverage-validated.json').write_text(json.dumps(orig,ensure_ascii=False,indent=1),encoding='utf8')
print('HEAD, 2572 entries, scratch sources, PWA manifest, 120 audit hashes OK',counts,sub)
print('production:',[n for n,r in orig['files'].items() if r['class']=='production'])
print('external pairs',len({(x['name'],x['version']) for f in ['Cargo.lock','src-tauri/Cargo.lock'] for x in tomllib.loads(P(f).read_text())['package'] if 'source' in x}))
with sync_playwright() as pw:
 b=pw.chromium.launch()
 pictures=sorted((d/'evidence/views').glob('*.png'))
 for i in range(0,len(pictures),12):
  p=b.new_page(viewport=dict(width=1080,height=990))
  p.set_content('<style>body{margin:0;display:grid;grid-template-columns:repeat(4,270px);background:#ddd}div{text-align:center;height:330px;font:16px Arial}img{width:266px;height:302px;object-fit:contain}</style>'+''.join('<div>'+f.stem+'<br><img src="data:image/png;base64,'+base64.b64encode(f.read_bytes()).decode()+'"></div>' for f in pictures[i:i+12]))
  p.screenshot(path=e/f'sheet{i}.png')
 b.close()

