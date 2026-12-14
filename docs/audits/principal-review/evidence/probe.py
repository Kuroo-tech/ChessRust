import sys,time,importlib,re
from pathlib import Path
from playwright.sync_api import sync_playwright,expect
sys.path.insert(0,str(Path('scripts').resolve()))
dest=Path(__file__).resolve().parent/'views'
def ready(p):
 expect(p.locator('#worker')).to_have_text('compat')
def saved(p):expect(p.locator('#local-save-status')).to_have_text('Saved on this device')
def move(p,m):
 p.locator('#practice-move').select_option(m)
def hot(p):
 p.locator('#opponent-time').select_option('2')
 p.locator('#start-hotseat').click()
 saved(p)
with sync_playwright() as pw,importlib.import_module('task12-browser').serve('dist') as url:
 b=pw.chromium.launch()
 print(b.version)
 for i in range(5):
  p=b.new_page(viewport=dict(width=390,height=844),has_touch=True)
  t=time.monotonic();p.goto(url);ready(p);print('fresh context goto+expect ms',round((time.monotonic()-t)*1000))
  if i!=4:p.close()
 hot(p)
 p.locator('#practice-game .board').scroll_into_view_if_needed()
 p.screenshot(path=dest/'hot.png')
 for i,m in enumerate('g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1 f6g8'.split()):
  t=time.monotonic();move(p,m)
  p.evaluate('()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(0))))')
  print(m,'select+2raf ms',round((time.monotonic()-t)*1000))
  saved(p)
  if i>=6:
   print(i+1,p.locator('#practice-game button:visible').all_text_contents())
   p.locator('#practice-move').scroll_into_view_if_needed()
   p.screenshot(path=dest/f'claim{i+1}.png')
 p.get_by_role('button',name='Claim repetition draw').click();saved(p)
 print(p.locator('#local-verdict').inner_text())
 c=b.new_context()
 c.add_init_script('Object.defineProperty(navigator,"locks",{value:undefined})')
 a=c.new_page();a.goto(url);ready(a);hot(a);move(a,'e2e4');saved(a)
 z=c.new_page();z.goto(url);ready(z)
 z.locator('[data-recover-id]').first.click()
 z.locator('#resume-game').click();saved(z);move(z,'e7e5');saved(z)
 move(a,'c7c5')
 for i in range(3):
  expect(a.locator('#local-save-status')).to_contain_text('Another window')
  print('conflict',i,a.locator('#local-save-status').inner_text(),a.locator('#practice-move').is_disabled())
  if i<2:a.locator('#retry-save').click();a.wait_for_timeout(400)
 a.locator('#retry-save').scroll_into_view_if_needed()
 a.screenshot(path=dest/'conflict.png')
 b.close()
