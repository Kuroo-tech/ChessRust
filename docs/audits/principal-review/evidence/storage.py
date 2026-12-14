import sys,importlib
from pathlib import Path
sys.path.insert(0,str(Path('scripts').resolve()))
from playwright.sync_api import sync_playwright,expect
with sync_playwright() as pw,importlib.import_module('task12-browser').serve('dist') as url:
 b=pw.chromium.launch()
 p=b.new_page()
 p.goto(url+'/opponents-bde896a5449b592e.css')
 assert p.evaluate("""()=>new Promise(resolve=>{let req=indexedDB.open("chess_rust_db",2);req.onsuccess=()=>{req.result.close();resolve(true)};req.onerror=()=>resolve(false)})""")
 p.goto(url);expect(p.locator('#worker')).to_have_text('compat')
 p.locator('#start-hotseat').click()
 expect(p.locator('#local-save-status')).to_contain_text('Unsaved')
 print('separate storage label',p.locator('#storage').inner_text(),'game',p.locator('#local-save-status').inner_text())
 print(p.evaluate('()=>indexedDB.databases()'))
 p.locator('#storage').scroll_into_view_if_needed()
 p.screenshot(path=Path(__file__).parent/'views'/'status.png')
 b.close()
