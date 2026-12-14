from pathlib import Path
import sys,importlib
from playwright.sync_api import sync_playwright,expect
sys.path.insert(0,str(Path('scripts').resolve()))
e=Path(__file__).parent
def openapp(c):
 p=c.new_page();p.set_default_timeout(4500);p.goto(url);expect(p.locator('#worker')).to_have_text('compat');return p
def status(p):return p.locator('#local-save-status')
def saved(p):expect(status(p)).to_have_text('Saved on this device')
def hot(p):
 p.locator('#start-hotseat').click()
def move(p,u):p.locator('#practice-move').select_option(u)
def rows(p):
 return p.evaluate("""async()=>{let db=await new Promise((resolve,reject)=>{let r=indexedDB.open('chess_rust_db');r.onsuccess=()=>resolve(r.result);r.onerror=reject})
 let r=db.transaction('repository').objectStore('repository').getAll()
 const all=await new Promise((resolve,reject)=>{r.onsuccess=()=>resolve(r.result);r.onerror=reject})
 db.close();return all.filter(x=>String(x).startsWith('{')).map(x=>JSON.parse(x)).filter(x=>x?.data?.moves).map(x=>[x.revision,x.data.moves.length,JSON.stringify(x.data.moves).includes('e7e5'),x.data.outcome||null])}""")
with sync_playwright() as pw,importlib.import_module('task12-browser').serve('dist') as url:
 b=pw.chromium.launch()
 print(b.version)
 for variant in ['standard','960']:
  c=b.new_context(locale='en-US');p=openapp(c)
  print('variants',p.locator('#opponent-variant option').all_text_contents())
  p.locator('#opponent-variant').select_option(variant)
  hot(p);saved(p)
  u=p.locator('#practice-move option').evaluate_all("a=>a.find(x=>x.textContent.startsWith('N')).value")
  t=u[0]+'8'+u[2]+'6'
  seq=[u,t,u[2:]+u[:2],t[2:]+t[:2]]*2
  print(variant,seq)
  for u in seq[:7]:move(p,u);saved(p)
  def count():return p.get_by_role('button',name='Claim repetition draw').count()
  print('ply7',count(),rows(p));assert count()==0
  move(p,seq[-1]);saved(p);assert count()==1
  p.get_by_role('button',name='Claim repetition draw').click();saved(p)
  print('ply8',rows(p));assert rows(p)[0][1]==8
  c.close()
 c=b.new_context(locale='en-US');p=openapp(c);p.locator('nav a[href="#train"]').click()
 print('Train',p.locator('#trainer').inner_text()[:350],p.locator('#trainer a').count())
 c.close()
 for locks in (True,False):
  c=b.new_context(locale='en-US')
  if not locks:c.add_init_script('Object.defineProperty(navigator,"locks",{value:undefined})')
  a=openapp(c);hot(a);saved(a);move(a,'e2e4');saved(a);other=openapp(c)
  other.locator('[data-recover-id]').first.click()
  if locks:
   expect(other.locator('#arena-status')).to_contain_text('another window');print('Web Locks excluded second tab');c.close();continue
  other.locator('#resume-game').click();saved(other);move(other,'e7e5');saved(other)
  other.close();move(a,'c7c5')
  for i in range(3):
   expect(status(a)).to_contain_text('Another window')
   print('writer closed, retry',i,status(a).inner_text(),rows(a))
   if i!=2:a.locator('#retry-save').click();a.wait_for_timeout(500)
  assert rows(a)[0][2]
  a.close();p=openapp(c);p.locator('[data-recover-id]').first.click()
  expect(p.locator('#resume-game')).to_be_visible()
  print('reopen winner',p.locator('#practice-game .moves').inner_text());c.close()
 for fault in ['abort','quota']:
  c=b.new_context(locale='en-US')
  c.add_init_script("""let put=IDBObjectStore.prototype.put;window.fail=false;IDBObjectStore.prototype.put=function(val,key){
   if(window.fail&&String(key).startsWith('record/active_game/')){
   window.fail=false;if(window.mode=='quota')throw new DOMException('fixture','QuotaExceededError')
   const r=put.call(this,val,key);this.transaction.abort();return r}
   return put.apply(this,arguments)}""")
  p=openapp(c);hot(p);saved(p)
  p.evaluate("m=>{window.mode=m;window.fail=true}",fault);move(p,'e2e4')
  expect(status(p)).to_contain_text('Unsaved')
  print(fault,'analysis',p.locator('#storage').inner_text(),'game',status(p).inner_text(),rows(p));assert rows(p)[0][1]==0
  p.locator('#retry-save').click();saved(p);assert rows(p)[0][1]==1;print('retry committed',rows(p));c.close()
 b.close()

