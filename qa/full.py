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
try:
 if not state()['settings']['place_new']:menu('Place New Windows Automatically')
 focus('PanePilotQA');check('fixture has three separate windows',len(frames('PanePilotQA'))==3)
 menu('Open PanePilot');time.sleep(1)
 check('GUI Accessibility permission', 'Allow Accessibility' not in panel_status())
 # Global shortcuts are exercised with real keystrokes.
 osa('tell application "System Events" to keystroke space using {control down, option down}')
 time.sleep(.5)
 check('global menu shortcut',bool(osa('tell application "System Events" to tell process "PanePilot" to get name of menu item 1 of menu 1 of menu bar item 1 of menu bar 2')))
 osa('tell application "System Events" to key code 53')
 before=frames('PanePilotQA');menu('Locked Apps (never moved automatically)','PanePilotQA');menu('Tidy Windows');time.sleep(3)
 check('app lock prevents Tidy movement',frames('PanePilotQA')==before)
 menu('Locked Apps (never moved automatically)','PanePilotQA');focus('PanePilotQA');menu('Lock Focused Window (until it closes)');locked=frames('PanePilotQA');locked_title=next(iter(locked));menu('Tidy Windows');time.sleep(3)
 check('individual window lock',frames('PanePilotQA').get(locked_title)==locked[locked_title],locked_title)
 focus('PanePilotQA');menu('Lock Focused Window (until it closes)')
 # Separate behavior switches persist and can be independently toggled.
 for title,key in [('Place New Windows Automatically','place_new'),('Grow Windows into Space That Opens Up','grow'),('Rearrange Unlocked Windows if Needed','rearrange')]:
  old=state()['settings'][key];menu(title);check('switch '+key,state()['settings'][key]!=old);menu(title)
 for title,key in [('Neighbouring Windows Follow When You Resize','push_resize'),('Snap Resized Edges to Neighbors, Halves and Thirds','snap_resize'),('Show Icons for Windows Stacked Behind','badges')]:
  old=state()['settings'][key];menu('Behaviour',title);check('switch '+key,state()['settings'][key]!=old);menu('Behaviour',title)
 # Pausing is explicit; current suite started automation via Tidy.
 menu('Pause All Automation');before=frames('PanePilotQA');set_size('PanePilotQA',(760,500));time.sleep(3);after=frames('PanePilotQA');check('paused resize changes only target',sum(before.get(k)!=v for k,v in after.items())<=1)
 # Undo stores the immediately preceding action separately from original recovery.
 menu('Tidy Windows');time.sleep(3);tidied=frames('PanePilotQA');focus('PanePilotQA');menu('Fill Free Space with Focused Window  (⌃⌥Return)');time.sleep(1);menu('Undo Last Action');time.sleep(2);check('step Undo restores previous action',frames('PanePilotQA')==tidied)
 # Save spots for every app, change a fixture frame, restore spots.
 menu('Spots (0)','Keep Every App Where It Is Now');count=len(state()['spots']);check('spots persisted',count>0)
 saved=sorted(frames('PanePilotQA').values());set_size('PanePilotQA',(730,470));menu(f'Spots ({count})','Restore These Spots');time.sleep(3);check('saved spots restore positions',sorted(frames('PanePilotQA').values())==saved)
 menu('Close Gaps Now (including screen edges)');time.sleep(2);check('close gaps action', 'Closed gaps' in panel_status())
 menu('Forget Learned Minimum Sizes');check('forget minimum sizes',state()['minimum']=={})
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
