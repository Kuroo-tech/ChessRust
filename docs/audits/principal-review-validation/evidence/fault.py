from pathlib import Path
exec(Path(__file__).with_name('play2.py').read_text().split('with sync_playwright()')[0])
with sync_playwright() as pw,importlib.import_module('task12-browser').serve('dist') as url:
 b=pw.chromium.launch()
 for mode in ['permission','version','normal']:
  c=b.new_context(locale='en-US')
  if mode=='permission':
   c.add_init_script("""const open=IDBFactory.prototype.open;IDBFactory.prototype.open=function(name,...args){if(name==='chess_rust_db')throw new DOMException('fixture','SecurityError');return open.call(this,name,...args)}""")
  if mode=='version':
   q=c.new_page();q.goto(url+'/'+next(Path('dist').glob('*.css')).name)
   q.evaluate("""()=>new Promise(r=>{const x=indexedDB.open('chess_rust_db',2);x.onsuccess=()=>{x.result.close();r(true)}})""")
   q.close()
  p=openapp(c);hot(p)
  if mode=='normal':saved(p)
  else:expect(status(p)).to_contain_text('Unsaved')
  print(mode,p.locator('#storage').inner_text(),status(p).inner_text(),'move disabled',p.locator('#practice-move').is_disabled(),'RAM only label',p.get_by_text('RAM only').count())
  if mode!='normal':
   p.locator('#retry-save').click();p.wait_for_timeout(350)
   print('retry',status(p).inner_text())
   p.locator('#local-save-status').scroll_into_view_if_needed()
   p.screenshot(path=e/(mode+'.png'))
  c.close()
 for i in range(4):
  c=b.new_context(locale='en-US')
  c.add_init_script('Object.defineProperty(navigator,"locks",{value:undefined})')
  a=openapp(c);hot(a);saved(a);move(a,'e2e4');saved(a)
  z=openapp(c);z.locator('[data-recover-id]').first.click()
  expect(z.locator('#resume-game')).to_be_visible()
  a.evaluate("""()=>{let bc=new BroadcastChannel('sync');window.bc=bc;bc.onmessage=()=>{let s=document.querySelector('#practice-move');s.value='c7c5';s.dispatchEvent(new Event('change',{bubbles:true}))}}""")
  z.evaluate("""()=>{new BroadcastChannel('sync').postMessage(true);document.querySelector('#resume-game').click()}""")
  a.wait_for_timeout(750)
  print(i,'race local c5 vs resume',status(a).inner_text(),status(z).inner_text(),rows(a))
  assert len(rows(a))==1 and sum('Unsaved' in status(t).inner_text() for t in (a,z))==1
  c.close()
 b.close()
