#!/usr/bin/env python3
"""Offline structural QA for ChessRust's canonical specification.

Development tool only. Requires Python 3.10+, jsonschema >=4.22,<5 and
its referencing dependency. No HTTP fetch, no application/runtime evidence.
"""
from __future__ import annotations
import copy
import json
import re
from pathlib import Path
from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[1]

def require(condition, message):
    if not condition:
        raise ValueError(message)

def strict_json(path):
    def pairs(items):
        result = {}
        for key, value in items:
            require(key not in result, f"Duplicate JSON key {key!r}: {path}")
            result[key] = value
        return result
    return json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=pairs,
                      parse_constant=lambda x: (_ for _ in ()).throw(ValueError(x)))

# §11.3 is a policy input. It adds no runtime wire or evidence schema.
budget = strict_json(ROOT / 'CONTRACTS/wasm-budgets.json')
require(set(budget) == {'baselineCommit', 'baselineSha256', 'warningPercent', 'criticalPercent', 'limits'},
        'Unexpected WASM budget fields')
require(all(re.fullmatch('[0-9a-f]{64}', budget[k]) for k in ('baselineCommit', 'baselineSha256')),
        'Expected SHA-256 source and accepted inventory identifiers')
require(set(budget['limits']) == {'ui', 'worker', 'account', 'multiplayer', 'offline', 'connected'},
        'Missing or unknown WASM component or profile')
require(all(type(value) is int and value > 0 for value in budget['limits'].values()),
        'WASM limits must be positive integer bytes')
require(0 < budget['warningPercent'] < budget['criticalPercent'] < 100, 'Invalid WASM utilization bands')

schemas = {p.name: strict_json(p) for p in sorted((ROOT/'SCHEMAS').glob('*.schema.json'))}
require(len(schemas) == 7, 'Expected seven schema files')
require(len({j['$id'] for j in schemas.values()}) == len(schemas), 'Duplicate schema identifiers')
registry = Registry().with_resources((j['$id'], Resource.from_contents(j)) for j in schemas.values())
validators = {}
for name, schema in schemas.items():
    Draft202012Validator.check_schema(schema)
    validators[name] = Draft202012Validator(schema, registry=registry, format_checker=FormatChecker())

# Reference closure: all schema IDs are locally registered, no remote retrieval.
def check_refs(node, root):
    if isinstance(node, dict):
        if '$ref' in node:
            value = node['$ref']
            base, _, fragment = value.partition('#')
            document = root if not base else next((s for s in schemas.values() if s['$id'] == base), None)
            require(document is not None, f'Unresolved schema reference {value}')
            if fragment:
                require(fragment.startswith('/'), f'Unsupported schema fragment {value}')
                for key in fragment[1:].split('/'):
                    document = document[key.replace('~1','/').replace('~0','~')]
        for value in node.values():
            check_refs(value, root)
    elif isinstance(node, list):
        for value in node:
            check_refs(value, root)
for s in schemas.values():
    check_refs(s, s)

manifest = strict_json(ROOT/'TASKS/tasks_manifest.json')
validators['task-manifest.schema.json'].validate(manifest)
require(manifest['spec_id'] == 'chessrust', 'Unexpected spec identity')
tasks = {t['id']:t for t in manifest['tasks']}
require(set(tasks) == set(range(1,31)) and len(manifest['tasks']) == 30, 'Invalid task IDs')
require(tasks[1]['dependencies'] == [], 'Task 1 must be the entry point')
require(set(tasks[30]['dependencies']) == set(range(1,30)), 'Task 30 must verify all prerequisites')
seen = set(); active = set(); order = []
def visit(n):
    require(n not in active, f'Dependency cycle at task {n}')
    if n in seen:
        return
    active.add(n)
    for d in tasks[n]['dependencies']:
        visit(d)
    active.remove(n); seen.add(n); order.append(n)
for n in tasks:
    visit(n)

def closure(ids):
    seen = set(ids)
    while True:
        new = seen | {d for n in seen for d in tasks[n]['dependencies']}
        if new == seen:
            return seen
        seen = new
preview = set(range(1,22)) | {27,29}
require(closure(preview) == preview, 'Offline preview must not depend on online work')
require(closure({28}) == set(range(1,30)), 'Task 28 must integrate both branches')
roadmap = (ROOT/'TASKS/tasks_roadmap.md').read_text(encoding='utf-8')
all_ids = set()
for n,t in tasks.items():
    p = ROOT/t['file']; s = p.read_text(encoding='utf-8')
    require(s.splitlines()[0] == f'# Task {n:02}/30 — {t["title"]}', f'Title mismatch task {n}')
    require('Planned — not implemented or verified' in s, f'Unexpected task state {n}')
    dline = next(line for line in s.splitlines() if line.startswith('Dependencies:'))
    deps = [int(x) for x in re.findall(r'\[(\d+)\]\(tasks_\d+\.md\)', dline)]
    require(deps == t['dependencies'], f'Task {n} dependency mismatch')
    for k in ('contracts','schemas'):
        folder = k.upper()
        links = re.findall(r'\(\.\./('+folder+r'/[^)]+)\)',s)
        require(set(links) == set(t[k]) and len(links)==len(t[k]), f'Task {n} {k} mismatch')
        require(all((ROOT/x).is_file() for x in t[k]), f'Missing input task {n}')
    ids = re.findall(r'\*\*(\d\d-[A-D])\*\*', s)
    require(ids == t['acceptance_ids'] == [f'{n:02}-{a}' for a in 'ABCD'], f'Acceptance mismatch task {n}')
    require(not all_ids.intersection(ids), 'Duplicate acceptance ID')
    all_ids.update(ids)
    row = f'| [{n:02}](tasks_{n}.md) | {t["title"]} | '+(', '.join(map(str,t['dependencies'])) or 'none')+f' | {n:02}-A..D |'
    require(row in roadmap, f'Roadmap mismatch task {n}')
require(len(all_ids)==120, 'Expected 120 acceptance IDs')

# Include untracked documentation and evidence. Cargo output can contain entire
# extracted historical releases whose relative links belong to a different tree.
link_count = 0
for p in sorted(ROOT.rglob('*.md')):
    parts = p.relative_to(ROOT).parts
    if parts[0] == "target" or parts[:2] == ("src-tauri", "target"):
        continue
    s=p.read_text(encoding='utf-8')
    require(not re.search(r'\b(?:[Vv][67](?:\.\d+)?|7\.0(?!\.\d))\b',s),f'Obsolete project label: {p.name}')
    for link in re.findall(r'\]\(([^)\s]+)\)',s):
        if re.match(r'^[a-zA-Z][a-zA-Z0-9+.-]*:',link) or link.startswith('#'):
            continue
        target=(p.parent/link.split('#',1)[0]).resolve()
        require(target.is_relative_to(ROOT) and target.exists(),f'Broken local link: {p.relative_to(ROOT)} → {link}')
        link_count += 1

# Structural fixtures, not actual chess moves, signatures, ratings or application evidence.
# For every discriminated payload variant, synthesize minimum shape and verify unknown/missing keys reject.
H='a'*64; FEN='rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'; UTC='2026-01-01T00:00:00Z'

def sample(s, root):
    if '$ref' in s:
        base,_,frag=s['$ref'].partition('#')
        doc = root if not base else next(x for x in schemas.values() if x['$id']==base)
        v=doc
        if frag:
            for key in frag[1:].split('/'):
                v=v[key.replace('~1','/').replace('~0','~')]
        return sample(v,doc)
    if 'const' in s: return s['const']
    if 'enum' in s: return s['enum'][0]
    if 'oneOf' in s: return sample(s['oneOf'][0],root)
    if 'anyOf' in s: return sample(s['anyOf'][-1],root)
    t=s.get('type')
    if t=='object': return {k:sample(s['properties'][k],root) for k in s.get('required',[])}
    if t=='array': return [sample(s['items'],root) for _ in range(s.get('minItems',0))]
    if t=='integer' or t=='number': return s.get('minimum',0)
    if t=='boolean': return False
    if t=='null': return None
    if t=='string':
        if s.get('format')=='date-time': return UTC
        pattern=s.get('pattern','')
        options=['a','a1','e2e4','01-A','a'*32,'a'*43,'a'*64,'a'*86,'a'*22,'TASKS/tasks_1.md','CONTRACTS/01-product.md','SCHEMAS/task-result.v1.schema.json']
        if pattern:
            options.insert(0, 'a'*max(s.get('minLength',1),1))
            for x in options:
                if re.fullmatch(pattern,x): return x
            raise ValueError(f'No synthetic sample for {pattern}')
        return 'x'*max(s.get('minLength',1),1)
    raise ValueError(f'Unknown fixture type {s}')

checks=0

def valid(name,x):
    global checks
    validators[name].validate(x);checks+=1

def invalid(name,x):
    global checks
    require(not validators[name].is_valid(x),f'Negative fixture unexpectedly accepted: {name}')
    checks+=1

def exercise_payload(name,branch,root):
    for cond in branch['allOf']:
        kind=cond['if']['properties']['kind']['const']
        value=sample(branch,root); value['kind']=kind
        schema=cond['then']['properties']['payload']
        value['payload']=sample(schema,root)
        # Set valid realtime clock values for nested clock fixture defaults.
        def repair(v):
            if isinstance(v,dict):
                if v.get('kind')=='realtime' and 'white_ms' in v:
                    v['white_ms']=60000;v['black_ms']=60000;v['correspondence_due_at']=None
                for child in v.values(): repair(child)
            elif isinstance(v,list):
                for child in v: repair(child)
        repair(value)
        valid(name,value)
        bad=copy.deepcopy(value);bad['payload']['unexpected_field']=True;invalid(name,bad)
        if value['payload']:
            bad=copy.deepcopy(value);bad['payload'].pop(next(iter(value['payload'])));invalid(name,bad)

for name in ('worker-protocol.v1.schema.json','signed-envelope.v1.schema.json'):
    exercise_payload(name,schemas[name],schemas[name])
name='online-protocol.v1.schema.json'
for branch in schemas[name]['oneOf']:
    exercise_payload(name,branch,schemas[name])
# Explicit clock variants: absence of a clock is not a zero-time clock.
name='online-protocol.v1.schema.json'
wire={'protocol_version':1,'message_type':'event','game_id':'fixture','revision':1,'seq':1,'kind':'suspended','payload':{'reason':'fixture','clock':{'kind':'untimed','white_ms':None,'black_ms':None,'active_side':None,'status':'paused','correspondence_due_at':None}}}
valid(name,wire)
bad=copy.deepcopy(wire);bad['payload']['clock']['white_ms']=0;invalid(name,bad)
cor=copy.deepcopy(wire);cor['payload']['clock'].update(kind='correspondence',status='running',active_side='white',correspondence_due_at=UTC);valid(name,cor)
bad=copy.deepcopy(cor);bad['payload']['clock']['correspondence_due_at']=None;invalid(name,bad)
# Valid receipt structures plus invalid rated/casual/cardinality combinations.
name='match-receipt.v1.schema.json';s=schemas[name]
receipt=sample(s,s);receipt.update(variant='standard',chess960_index=None,start_fen=FEN,mode='ai_ranked',result='white_win',rating_status='rated',committed_at=UTC)
event=sample(s['properties']['rating_events']['items'],s)
receipt['rating_events']=[event];valid(name,receipt)
bad=copy.deepcopy(receipt);bad['rating_events']=[];invalid(name,bad)
bad=copy.deepcopy(receipt);bad['mode']='casual';invalid(name,bad)
bad=copy.deepcopy(receipt);bad['result']='aborted';invalid(name,bad)
paired=copy.deepcopy(receipt);paired['mode']='public_ranked';paired['rating_events']=[event,dict(event,account_id='another')];valid(name,paired)
bad=copy.deepcopy(paired);bad['rating_events']=[event];invalid(name,bad)
unrated=copy.deepcopy(receipt);unrated['rating_status']='unrated';unrated['rating_events']=[];valid(name,unrated)
bad=copy.deepcopy(unrated);bad['rating_events']=[event];invalid(name,bad)
# Check every portable record discriminator, including local references, in part and single envelope.
name='export-bundle.v1.schema.json';s=schemas[name];rec=s['$defs']['record'];types=rec['properties']['type']['enum']
for kind in types:
    value=sample(rec,s);value['type']=kind
    schema=s['$defs']['data_'+kind]
    if kind=='server_receipt':
        value['data']=sample(schema,s)
        value['data']['receipt']=unrated
        for point in ('started','finished'):
            value['data']['transcript'][point]['clock']['kind']='untimed'
    elif kind=='peer_envelope':
        peer=schemas['signed-envelope.v1.schema.json'];v=sample(peer,peer);v['kind']='move';v['payload']={'uci':'e2e4'};value['data']=v
    else: value['data']=sample(schema,s)
    part={'schema_version':1,'kind':'part','snapshot_id':'fixture','index':0,'records':[value]}
    valid(name,part)
    wrapper={'schema_version':1,'kind':'single','manifest':{'schema_version':1,'kind':'manifest','snapshot_id':'fixture','created_at':UTC,'part_count':1,'parts':[{'index':0,'bytes':1,'records':1,'sha256':H}]},'part':part}
    valid(name,wrapper)
    bad=copy.deepcopy(part);bad['records'][0].pop('record_version');invalid(name,bad)
    bad=copy.deepcopy(part);bad['records'][0]['data']=None;invalid(name,bad)
# Evidence status constraints: only synthetic placeholders, do not emit result.json.
name='task-result.v1.schema.json';s=schemas[name]
r=sample(s,s);r.update(task_id=1,status='verified-local',branch_blockers=[])
r['acceptance']=[{'id':f'01-{a}','status':'pass','evidence_paths':['synthetic-fixture-only'],'reason':''} for a in 'ABCD']
r['purity']['status']='pass';r['blockers']=[];valid(name,r)
bad=copy.deepcopy(r);bad['acceptance'][0]['status']='not-run';invalid(name,bad)
bad=copy.deepcopy(r);bad['purity']['status']='fail';invalid(name,bad)
bad=copy.deepcopy(r);bad['blockers']=['Unresolved Core issue'];invalid(name,bad)
print(f'PASS: {len(schemas)} Draft 2020-12 schemas; local reference closure; 30 tasks; 120 acceptance IDs; {link_count} Markdown links; DAG and independent preview branch; {checks} positive/negative structural fixtures.')
print('This is specification QA only. No Rust implementation, build, signature, runtime or performance has been verified.')
