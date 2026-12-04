from pathlib import Path
exec(Path('panepilot/qa/full.py').read_text().split('try:\n')[0].replace('full-results.json','switch-results.json'))
exec(Path('panepilot/qa/desktop.py').read_text().split('report={}')[0].split('def snapshot():')[1].split('def click')[0].join(['def snapshot():','']))
created=0
original_flags={k:state()['settings'][k] for k in ['place_new','grow','rearrange']}
def flag(title,key,value):
 if state()['settings'][key]!=value:menu(title)
def new_finder():
 global created
 osa('tell application "System Events" to tell process "Finder"\nset frontmost to true\nkeystroke "n" using command down\nend tell');created+=1;time.sleep(4)
def close_finder():
 global created
 osa('tell application "System Events" to tell process "Finder"\nset frontmost to true\nkeystroke "w" using command down\nend tell');created-=1;time.sleep(4)
def unchanged(before,after):return all(k in after and before[k]==after[k] for k in before if not k.startswith('Finder|'))
try:
 menu('Open PanePilot');menu('Tidy Windows');time.sleep(3)
 flag('Place New Windows Automatically','place_new',False);flag('Grow Windows into Space That Opens Up','grow',False)
 before=snapshot();new_finder();after=snapshot();check('disabled new-window placement leaves neighbors unchanged',unchanged(before,after))
 flag('Place New Windows Automatically','place_new',True);new_finder();check('enabled new-window placement arranges new window','Arranged' in panel_status(),panel_status())
 before=snapshot();close_finder();check('disabled growth leaves remaining windows unchanged',unchanged(before,snapshot()))
 flag('Rearrange Unlocked Windows if Needed','rearrange',False);before=snapshot();new_finder();after=snapshot();check('non-rearranging placement protects existing neighbors',unchanged(before,after));check('non-rearranging action executed','without rearranging neighbors' in panel_status(),panel_status())
 REPORT['complete']=True
except Exception as e:REPORT['error']=str(e);print('ERROR',e,flush=True)
finally:
 try:
  menu('Restore Original Layout and Pause')
  while created>0:close_finder()
  for title,key in [('Place New Windows Automatically','place_new'),('Grow Windows into Space That Opens Up','grow'),('Rearrange Unlocked Windows if Needed','rearrange')]:flag(title,key,original_flags[key])
 except Exception as e:REPORT['cleanup_error']=str(e)
 Path('panepilot/qa/switch-results.json').write_text(json.dumps(REPORT,indent=2))
