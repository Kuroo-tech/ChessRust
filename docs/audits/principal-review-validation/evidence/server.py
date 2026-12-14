import runpy
s=runpy.run_path('scripts/task23-server.py')
old=s['terminal_rules']
def extra(client,white,black,binary,env):
 old(client,white,black,binary,env)
 game=s['reserve'](binary,env,s['pair'](white,black))
 rev=s['start'](client,white[0],black[0],game)
 with client.ws(white[0]) as w,client.ws(black[0]) as b:
  for i,u in enumerate(('g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1').split()):
   ack,_=s['send']((w,b)[i%2],s['request'](game,rev,'move',{'uci':u}))
   rev=ack['revision']
  s['send'](b,s['request'](game,rev,'claim_draw',{'proposed_uci':None}),'invalid_command')
  ack,events=s['send'](b,s['request'](game,rev,'claim_draw',{'proposed_uci':'f6g8'}))
  print('terminal',events[-1]['payload']['termination'])
 data=s['receipt'](client,black[0],game)
 print('result',data['result'],'snapshot ply',s['snapshot'](client,white[0],game)['payload']['ply'])
 assert data['result']=='draw' and s['snapshot'](client,white[0],game)['payload']['ply']==7
s['main'].__globals__['terminal_rules']=extra
s['main']()
