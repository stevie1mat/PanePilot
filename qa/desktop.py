import subprocess,time,json
from pathlib import Path

def osa(s):
    p=subprocess.run(['osascript','-e',s],text=True,capture_output=True,timeout=25)
    if p.returncode:raise RuntimeError(p.stderr)
    return p.stdout.strip()

def snapshot():
    text=osa('''tell application "System Events"
set output to ""
repeat with p in (every process whose background only is false)
try
repeat with w in windows of p
set xy to position of w
set wh to size of w
set output to output & (name of p) & tab & (name of w) & tab & (item 1 of xy) & tab & (item 2 of xy) & tab & (item 1 of wh) & tab & (item 2 of wh) & linefeed
end repeat
end try
end repeat
return output
end tell''')
    result={}
    for line in text.splitlines():
        p=line.split('\t')
        if len(p)==6:result['|'.join(p[:2])]=list(map(float,p[2:]))
    return result

def click(name):
    return osa(f'''tell application "System Events" to tell process "PanePilot"
click button "{name}" of window "PanePilot"
return value of every static text of window "PanePilot"
end tell''')

report={}
report['original']=snapshot()
report['tidy_status']=click('Tidy Windows')
time.sleep(4)
report['tidied']=snapshot()
# Resize one real Finder window, preserving its position.
osa('tell application "System Events" to tell process "PanePilotQA" to set size of window 1 to {850, 600}')
time.sleep(5)
report['resized']=snapshot()
report['resize_status']=osa('tell application "System Events" to tell process "PanePilot" to get value of every static text of window "PanePilot"')
report['neighbors_changed']=[k for k,v in report['tidied'].items() if k in report['resized'] and report['resized'][k]!=v]
# Repeated Tidy must not replace the original snapshot.
report['second_tidy_status']=click('Tidy Windows')
time.sleep(3)
# Pause before restoring, reproducing the user's sequence.
osa('tell application "System Events" to tell process "PanePilot" to click checkbox 1 of window "PanePilot"')
report['undo_status']=click('Restore Original')
time.sleep(3)
report['restored']=snapshot()
report['mismatches']={k:{'original':v,'restored':report['restored'].get(k)} for k,v in report['original'].items() if k in report['restored'] and any(abs(a-b)>3 for a,b in zip(v,report['restored'][k]))}
Path('panepilot/qa/desktop-results.json').write_text(json.dumps(report,indent=2))
print(json.dumps({k:report[k] for k in ['tidy_status','resize_status','neighbors_changed','undo_status','mismatches']},indent=2))
