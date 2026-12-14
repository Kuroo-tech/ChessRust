import hashlib,json,subprocess as sp,re,os,tomllib
from pathlib import Path as P
e=P(__file__).resolve().parent
d=e.parent
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def git(*a):return sp.check_output(['git',*a],text=True).splitlines()
def read(p):return p.read_text(encoding='utf-8-sig')
def save(p,o):p.write_text(json.dumps(o,ensure_ascii=False,indent=1)+'\n',encoding='utf8')
c=json.loads(read(d/'coverage.json'))
F=json.loads(read(d/'findings.json'))
direct="""AGENTS.md docs.md docs/AGENTS.md docs/design/README.md docs/design/implementation-roadmap.md docs/design/UX-09.md docs/design/UX-10.md docs/design/states.md docs/task-1-adr.md docs/offline-preview.md docs/purity-exceptions.md README.md SECURITY.md LICENSE CONTRIBUTING.md CHANGELOG.md THIRD_PARTY_NOTICES.md TASKS/tasks_manifest.json Cargo.toml index.html Trunk.toml pwa/sw.js tools/check_spec.py src-tauri/src/lib.rs src-tauri/build.rs src-tauri/tauri.conf.json src-tauri/capabilities/task1-local.json evidence/task_23/result.json""".split()
for prefix,names in {'crates/chess-ui/src/':'web board game_lease local_game opponents local_review worker_client settings trainer','crates/chess-core/src/':'game adjudication','crates/chess-server/src/':'auth match_service match_game match_rating','crates/chess-store/src/':'repository web','crates/chess-bot/src/':'search/mod review/mod policy'}.items():
 direct.extend(prefix+n+'.rs' for n in names.split())
direct.extend('scripts/'+n+'.py' for n in 'task12-browser task16-browser task18-browser task20-browser task21-browser task22-server task23-server task27-browser ux-board ux-screens ux-layout ux-navigation ux-preferences ux-review ux-journey ux-audit ux-recovery ux-study ux-motion milestone-browser package-pwa task1-purity'.split())
direct+=['scripts/task1-bundles.mjs','crates/chess-core/tests/standard.rs','crates/chess-connect/src/lib.rs','crates/chess-server/tests/postgres.rs','crates/chess-server/migrations/0002_live_authority.up.sql','crates/chess-ui/Cargo.toml','crates/chess-server/Cargo.toml','assets/opponents.css']
direct.extend(n for n in c['files'] if n.startswith(('CONTRACTS/01','CONTRACTS/02','CONTRACTS/03','CONTRACTS/07','CONTRACTS/11','CONTRACTS/12','.github/workflows/ci','.github/workflows/security','.github/workflows/native','.github/workflows/web')))
for n in direct:c['files'][n]['review']='excerpt'
c['indirect_by_suite']={'host':['test','check','clippy'],'wasm':['features','wasm','wasmlint','trunk','graph'],'ui':['screens','probe','board','gestures','layoutEN','nav','prefs','journey','branch','arena2','review','flag'],'store':['redb','storage','recovery','train','study'],'server':['db22','db23'],'shell':['shell2','shelllint','shelltest','shellfmt'],'pwa':['pwa2','bundle','installEN'],'spec':['spec-root','ux']}
c['not_verified']=['line coverage','native interactive and packaging','Linux and Android runtime','public online client and staging','external dependency advisory refresh','WAN, battery, long soak and human usability']
c['direct_visual']=['dark-390','light-1440','hot','modal','study-320','trainer-390','light-844','vi','dark-768','claim7']
save(d/'coverage.json',c)
assert len(c['files'])==2572 and len(git('ls-files'))==2567
assert git('rev-parse','HEAD')==[c['head']]
assert all(sha(P(n))==v['sha256'] for n,v in c['files'].items())
assert git('status','--short','-uall','--','.',':(exclude)docs/audits/principal-review')==[x for x in read(e/'baseline.log').splitlines() if x.startswith('?? ')]
sp.run(['git','diff','--check'],check=True)
assert not git('diff','HEAD','--name-only')
assert len(F)==8 and len({f['id'] for f in F})==8
road=read(d/'14-master-roadmap.md')
for f in F:
 assert all(f.values()) and len(f)==22
 for r in f['references']:
  n,lines=r.split(':')
  assert max(map(int,re.findall('[0-9]+',lines)))<=len(read(P(n)).splitlines()),r
 for n in f['evidence']:assert (e/n).is_file(),n
 tasks=[t for t in (d/'tasks').glob('*.md') if f['id'] in read(t)]
 assert len(tasks)==1 and tasks[0].name in road and tasks[0].stem in read(tasks[0])
 assert f['id'] in read(d/'00-executive-summary.md')
runs=[json.loads(x) for x in read(e/'runs.ndjson').splitlines()]
assert len(runs)==45 and all((e/(r[0]+'.log')).exists() for r in runs)
assert {r[0] for r in runs if r[2]}=={'shell','spec','install','pwa','arena','layout'}
for tag,count in [('test',90),('redb',7),('shelltest',0)]:
 assert sum(map(int,re.findall(r'test result: ok. (\d+) passed',read(e/(tag+'.log')))))==count
scores=re.findall(r'\| (\d+|Not Verified)\s*/\s*(\d+) \|',read(d/'12-quality-scorecard.md'))
assert sum(int(i) for i,j in scores if i.isdigit())==70 and sum(int(j) for i,j in scores)==100,scores
assert len({(p['name'],p['version']) for n in ['Cargo.lock','src-tauri/Cargo.lock'] for p in tomllib.loads(read(P(n)))['package'] if 'source' in p})==598
b=json.loads(read(e/'bundle.log'))['full']
assert sum(i['brotli'] for i in b['files'] if i['name'].endswith('.wasm'))==1133882
assert len(list((e/'views').glob('*.png')))==33
for p in d.rglob('*'):
 if p.is_file() and p.suffix!='.png':
  assert os.environ['USERPROFILE'].split('\\')[-1].lower() not in read(p).lower(),p
print('OK 2572 original working files SHA256 unchanged, git diff --check, unchanged untracked outside audit, HEAD unchanged')
print('OK 8 findings x 22 fields, source bounds and evidence, 8 mapped tasks, 45 runs, tests, 33 captures, lock count, WASM totals, score 70/93 + NV 7')
print('Direct excerpts',len(set(direct)),'Tested subsets per coverage.json. No product release attestation.')


