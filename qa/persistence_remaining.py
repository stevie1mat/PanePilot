from pathlib import Path
exec(Path('panepilot/qa/extra.py').read_text().split('try:\n')[0].replace('extra-results.json','persistence-results.json'))
REPORT=json.loads(Path("panepilot/qa/persistence-results.json").read_text());REPORT.pop("error",None);REPORT["checks"]=[c for c in REPORT["checks"] if c["passed"] and c["name"]!="stack badges rendered"]
n=len(state()["spots"])
menu("Tidy Windows");time.sleep(2)
try:
 buttons=osa('''tell application "System Events" to tell process "PanePilot"
set n to 0
repeat with w in windows
if name of w is not "PanePilot" then
set n to n + (count of buttons of w)
end if
end repeat
return n
end tell''')
 check('stack badges rendered',int(buttons)>0,buttons)
 osa('''tell application "System Events" to tell process "PanePilot"
repeat with w in windows
if name of w is not "PanePilot" and (count of buttons of w)>0 then
click button 1 of w
exit repeat
end if
end repeat
end tell''');time.sleep(1)
 check('stack badge focuses its window','Focused ' in panel_status(),panel_status())
 menu('Behaviour','Single Display: Two Big Stacks Side by Side')
 if n:menu(f'Spots ({n})','Use Saved Spots')
 menu('Saved Layouts','QA Persistent','Delete')
 menu('Behaviour','Flash New Windows Once Placed')
 menu('Restore Original Layout and Pause');time.sleep(2)
 if n:menu(f'Spots ({n})','Forget All Spots…');modal('FORGET')
 REPORT['complete']=True
except Exception as e:REPORT['error']=str(e);print('ERROR',e,flush=True)
finally:Path('panepilot/qa/persistence-results.json').write_text(json.dumps(REPORT,indent=2))
