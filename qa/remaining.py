import subprocess,time,json,os
from pathlib import Path
REPORT={'checks':[]}
def osa(s):
 p=subprocess.run(['osascript','-e',s],text=True,capture_output=True,timeout=25)
 if p.returncode:raise RuntimeError(p.stderr.strip())
 return p.stdout.strip()
def q(s):return json.dumps(s,ensure_ascii=False)
def menu(*path):
 # Escape any open menu, then use actual native menu items.
 osa('tell application "System Events" to key code 53')
 base='menu 1 of menu bar item 1 of menu bar 2'
 s='tell application "System Events" to tell process "PanePilot"\nclick menu bar item 1 of menu bar 2\n'
 for title in path[:-1]:
  s+=f'click menu item {q(title)} of {base}\n';base=f'menu 1 of menu item {q(title)} of {base}'
 s+=f'click menu item {q(path[-1])} of {base}\nend tell'
 result=osa(s)
 time.sleep(.45)
 return result
def state():return json.loads((Path.home()/'Library/Application Support/PanePilot/state.json').read_text())
def frames(app):
 raw=osa(f'''tell application "System Events" to tell process {q(app)}
set output to ""
repeat with w in windows
set xy to position of w
set wh to size of w
set output to output & name of w & tab & item 1 of xy & tab & item 2 of xy & tab & item 1 of wh & tab & item 2 of wh & linefeed
end repeat
return output
end tell''')
 out={}
 for line in raw.splitlines():
  p=line.split('\t')
  if len(p)==5:out[p[0]]=list(map(float,p[1:]))
 return out
def check(name,ok,detail=None):
 REPORT['checks'].append({'name':name,'passed':bool(ok),'detail':detail});Path('panepilot/qa/full-results.json').write_text(json.dumps(REPORT,indent=2));print(name,':',ok,detail or '',flush=True)
 if not ok:raise AssertionError(name)
def focus(app):osa(f'tell application "System Events" to tell process {q(app)} to set frontmost to true');time.sleep(1.3)
def set_size(app,size):osa(f'tell application "System Events" to tell process {q(app)} to set size of window 1 to {{{size[0]},{size[1]}}}')
def panel_status():return osa('tell application "System Events" to tell process "PanePilot" to get value of every static text of window "PanePilot"')
REPORT=json.loads(Path("panepilot/qa/full-results.json").read_text());REPORT.pop("error",None)
REPORT["checks"]=[c for c in REPORT["checks"] if c["name"]!="two stack mode"]
count=len(state()["spots"])
if state()["settings"]["laptop_stacks"]:menu("Behaviour","Single Display: Two Big Stacks Side by Side")
try:
 menu(f'Spots ({count})','Use Saved Spots')
 menu('Behaviour','Single Display: Two Big Stacks Side by Side');menu('Tidy Windows');time.sleep(3);check('two stack mode',len(set(tuple(v) for v in frames('PanePilotQA').values()))<=2)
 menu('Behaviour','Single Display: Two Big Stacks Side by Side');menu(f'Spots ({count})','Use Saved Spots');menu('Tidy Windows');time.sleep(3)
 focus('PanePilotQA');menu("Merge PanePilotQA's Windows into One");time.sleep(3);check('native merge into tabs',len(frames('PanePilotQA'))==1)
 menu('Restore Original Layout and Pause');time.sleep(2)
 check('usage counters recorded',bool(state()['usage']))
 check('log exists',(Path.home()/'Library/Application Support/PanePilot/panepilot.log').exists())
 REPORT['complete']=True
except Exception as e:
 REPORT['error']=str(e);print('ERROR',e,flush=True)
finally:
 Path('panepilot/qa/full-results.json').write_text(json.dumps(REPORT,indent=2))
