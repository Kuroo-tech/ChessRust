import hashlib, json, subprocess as sp, re, collections, os
from pathlib import Path as P
e=P(__file__).resolve().parent
v=e.parent
d=v.with_name('principal-review')
def read(p):return p.read_text(encoding='utf-8-sig')
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def git(*a):return sp.check_output(['git',*a],text=True).splitlines()
C=json.loads(read(v/'coverage-validated.json'))
F=json.loads(read(v/'findings-validated.json'))
assert git('rev-parse','HEAD')==[C['head']] and not git('diff','HEAD','--name-only')
sp.run(['git','diff','--check'],check=True)
assert {n for n in git('ls-files','--cached','--others','--exclude-standard') if not n.startswith('docs/audits/principal-review-validation/')}==set(C['files'])|{'docs/audits/principal-review/'+n for n in C['archive']}
assert all(sha(P(n))==r['sha256'] for n,r in C['files'].items())
assert all(sha(d/n)==r['hash'] for n,r in C['archive'].items())
assert len(C['files'])==2572 and len(C['archive'])==121
assert sum(r['review']=='excerpt' for r in C['files'].values())==88
assert sum(r['class']=='production' and r['review']=='excerpt' for r in C['files'].values())==26
assert sum(C['counts'].values())==2572 and C['counts']['production']==89
print('HEAD unchanged. git diff --check OK. 2572 baseline files + 121 old dossier files SHA-256 unchanged. Production excerpts 26/89.')
runs=[json.loads(l) for l in read(e/'runs.ndjson').splitlines()]
assert len(runs)==16 and {r[0] for r in runs if r[2]}=={'claims','play','layoutVI','installVI'}
assert all((e/(r[0]+'.log')).exists() for r in runs)
for tag,n in [('core',47),('native',7)]:
 assert len(re.findall(r'^test .*ok$',read(e/(tag+'.log')),re.M))==n
for file,words in {'server':['result draw snapshot ply 7'],'play2':['reopen winner e4','writer closed, retry 2','Web Locks excluded second tab'],'claims2':['after=1 plies=7','after=0 plies=7','local DTO? true'],'measure':['metadata union 526'],'scope':['external pairs 598'],'layoutVI':['Lật bàn cờ'],'installVI':['Đã cài bản ngoại tuyến'],'fault':['permission committed Unsaved','version committed Unsaved']}.items():
 for word in words:assert word in read(e/(file+'.log')),word
assert read(e/'fault.log').count('race local c5 vs resume')==4 and read(e/'auto.log').count('claim visible after 8 True')==2
assert read(e/'play2.log').count('ply7 0')==2
print('16 runner entries, 12 success, 2 locale failures, 2 corrected harness attempts. Core 47 native 7. Claim, WSS, IDB, locale and metadata observations matched.')
assert len(F)==11 and collections.Counter(x['status'] for x in F[:8])=={'CONFIRMED':5,'PARTIALLY CONFIRMED':3}
assert {x['id'] for x in F[:8]}=={x['id'] for x in json.loads(read(d/'findings.json'))}
road=read(v/'12-final-implementation-roadmap.md')
assert len(list((v/'tasks').glob('*.md')))==10
for x in F:
 assert all((e/f).exists() for f in x['evidence'])
 t=v/'tasks'/(x['task']+'.md')
 assert x['id'] in read(t) and x['task'] in road
 assert all(k in read(t) for k in ['Phụ thuộc','Ngoài phạm vi','Hồi quy','Bất biến','Bằng chứng','13-release-gates.md'])
assert len(list(v.glob('[0-9][0-9]-*.md')))==15
for p in v.rglob('*.md'):
 for n in re.findall(r'\]\(([^)\s]+)\)',read(p)):
  if not n.startswith('https://'):assert (p.parent/n).is_file(),n
for p in v.rglob('*'):
 if p.is_file() and p.suffix!='.png':assert os.environ['USERNAME'].lower() not in read(p).lower(),p
print('8 previous + 3 supplemental findings, 10 scoped tasks, all local links, gates and evidence paths checked.')
