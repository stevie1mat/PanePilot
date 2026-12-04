from pathlib import Path
exec(Path('panepilot/qa/full.py').read_text().split('try:\n')[0].replace('full-results.json','drag-results.json'))
def auto(enable):
 value=osa('tell application "System Events" to tell process "PanePilot" to get value of checkbox 1 of window "PanePilot"')
 if (value=='1')!=enable:menu('Pause All Automation')
def setup():
 auto(False)
 for name,x,y,w,h in [('QA Window 1',100,150,550,400),('QA Window 2',950,150,550,650),('QA Window 3',100,650,550,300)]:
  osa(f'tell application "System Events" to tell process "PanePilotQA"\nset position of window {q(name)} to {{{x},{y}}}\nset size of window {q(name)} to {{{w},{h}}}\nend tell')
 focus('PanePilotQA');osa('tell application "System Events" to tell process "PanePilotQA" to perform action "AXRaise" of window "QA Window 1"');time.sleep(1.2)
 auto(True);time.sleep(1)
def drag(start,end,shift=False):
 subprocess.run(['panepilot/qa/drag',*map(str,[*start,*end])]+(['shift'] if shift else []),check=True,timeout=10);time.sleep(2.5)
def overlap(a,b):return a[0]<b[0]+b[2]-2 and b[0]<a[0]+a[2]-2 and a[1]<b[1]+b[3]-2 and b[1]<a[1]+a[3]-2
def same(a,b):return all(abs(x-y)<4 for x,y in zip(a,b))
hidden=[]
try:
 menu('Open PanePilot')
 # Isolate the fixture while preserving every user's window and its visibility.
 names=osa('tell application "System Events" to get name of every process whose background only is false and visible is true').split(', ')
 for name in names:
  if name not in ['PanePilot','PanePilotQA','System Events']:
   try:osa(f'tell application "System Events" to tell process {q(name)} to set visible to false');hidden.append(name)
   except Exception:pass
 setup();before=frames('PanePilotQA');drag((250,162),(1120,175));after=frames('PanePilotQA')
 REPORT['split_before']=before;REPORT['split_after']=after
 check('drag onto window splits target',not overlap(after['QA Window 1'],after['QA Window 2']) and after['QA Window 1']!=before['QA Window 1'] and after['QA Window 2']!=before['QA Window 2'],after)
 # Shift-drop swaps both complete frames.
 before=after;a=before['QA Window 1'];b=before['QA Window 2']
 focus('PanePilotQA');osa('tell application "System Events" to tell process "PanePilotQA" to perform action "AXRaise" of window "QA Window 1"');time.sleep(1)
 drag((a[0]+140,a[1]+12),(b[0]+170,b[1]+30),True);after=frames('PanePilotQA')
 check('shift-drop swaps windows',same(after['QA Window 1'],b) and same(after['QA Window 2'],a),after)
 # Empty-area drop should fill a free rectangle.
 setup();before=frames('PanePilotQA');drag((250,162),(750,130));after=frames('PanePilotQA')
 check('empty-space drag fills available region',after['QA Window 1']!=before['QA Window 1'] and not overlap(after['QA Window 1'],after['QA Window 2']) and not overlap(after['QA Window 1'],after['QA Window 3']),after)
 REPORT['complete']=True
except Exception as e:REPORT['error']=str(e);print('ERROR',e,flush=True)
finally:
 try:auto(False)
 except Exception:pass
 for name in hidden:
  try:osa(f'tell application "System Events" to tell process {q(name)} to set visible to true')
  except Exception:pass
 try:menu('Restore Original Layout and Pause')
 except Exception:pass
 Path('panepilot/qa/drag-results.json').write_text(json.dumps(REPORT,indent=2))
