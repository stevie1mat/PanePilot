from pathlib import Path
exec(Path('panepilot/qa/full.py').read_text().split('try:\n')[0].replace('full-results.json','extra-results.json'))
def modal(value=None):
 time.sleep(.6)
 if value is not None:
  osa(f'tell application "System Events" to tell process "PanePilot" to set value of text field 1 of window 1 to {q(value)}')
 osa('tell application "System Events" to tell process "PanePilot" to click button "OK" of window 1')
 time.sleep(.6)
REPORT=json.loads(Path("panepilot/qa/extra-results.json").read_text());REPORT.pop("error",None);REPORT["checks"]=[c for c in REPORT["checks"] if c["passed"]]
try:
 # A natural-language request must travel through the model, not the local grammar.
 menu('Open PanePilot');osa('tell application "System Events" to tell process "PanePilot"\nset value of text field 1 of window "PanePilot" to "bring PanePilotQA to the front"\nclick button "Ask AI" of window "PanePilot"\nend tell')
 status=''
 for i in range(65):
  time.sleep(1);status=panel_status()
  if 'Focused PanePilotQA.' in status or 'failed' in status.lower() or 'unavailable' in status.lower():break
 check('real GUI on-device AI request','Focused PanePilotQA.' in status,status)
 front=osa('tell application "System Events" to get name of first process whose frontmost is true')
 check('AI action actually focused the requested app',front=='PanePilotQA',front)
 # Update check opens the native local-release result dialog.
 menu('Check for Updates…');time.sleep(.5)
 text=osa('tell application "System Events" to tell process "PanePilot" to get value of every static text of window 1')
 check('local update check dialog','latest locally available' in text,text);modal()
 # Show Log opens the actual log file.
 menu('Show Log');check('user-facing log command','Opened PanePilot log.' in panel_status())
 # Leave restoration and pause in a known state.
 menu('Restore Original Layout and Pause');time.sleep(2)
 REPORT['complete']=True
except Exception as e:REPORT['error']=str(e);print('ERROR',e,flush=True)
finally:Path('panepilot/qa/extra-results.json').write_text(json.dumps(REPORT,indent=2))
