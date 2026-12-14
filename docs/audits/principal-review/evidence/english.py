import runpy,sys
from pathlib import Path
from playwright.sync_api import BrowserType
start=BrowserType.launch_persistent_context
def english(self,*a,**kw):
 kw.setdefault('locale','en-US')
 return start(self,*a,**kw)
BrowserType.launch_persistent_context=english
sys.argv=sys.argv[1:]
sys.path.insert(0,str(Path('scripts').resolve()))
runpy.run_path(sys.argv[0],run_name='__main__')
