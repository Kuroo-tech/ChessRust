from pathlib import Path
exec(Path(__file__).with_name('play2.py').read_text().split('with sync_playwright()')[0])
with sync_playwright() as pw,importlib.import_module('task12-browser').serve('dist') as url:
 b=pw.chromium.launch()
 for variant in ['standard','960']:
  c=b.new_context(locale='vi-VN');p=openapp(c)
  p.locator('#opponent-variant').select_option(variant);hot(p)
  u=p.locator('#practice-move option').evaluate_all("a=>a.find(x=>x.value[1]==='1'&&x.value[3]==='3').value")
  t=u[0]+'8'+u[2]+'6'
  for i,m in enumerate([u,t,u[2:]+u[:2],t[2:]+t[:2]]*4):
   move(p,m);expect(status(p)).to_have_text('Đã lưu trên thiết bị này')
   if i==7:print(variant,'claim visible after 8',p.get_by_text('Đòi hòa lặp thế cờ',exact=True).is_visible())
  verdict=p.locator('#local-verdict')
  print(variant,verdict.inner_text(),rows(p))
  assert rows(p)[0][3]['reason']=='FivefoldRepetition'
  verdict.scroll_into_view_if_needed();p.screenshot(path=e/(variant+'-five.png'))
  c.close()
 b.close()
