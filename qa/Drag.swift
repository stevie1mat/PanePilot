import CoreGraphics
import Foundation
let n=CommandLine.arguments.dropFirst().compactMap(Double.init)
guard n.count>=4 else{exit(2)}
let source=CGEventSource(stateID:.combinedSessionState)
let flags:CGEventFlags=CommandLine.arguments.contains("shift") ? .maskShift : []
func event(_ kind:CGEventType,_ x:Double,_ y:Double){let e=CGEvent(mouseEventSource:source,mouseType:kind,mouseCursorPosition:CGPoint(x:x,y:y),mouseButton:.left)!;e.flags=flags;e.post(tap:.cghidEventTap)}
event(.mouseMoved,n[0],n[1]);usleep(150000);event(.leftMouseDown,n[0],n[1]);usleep(300000)
for i in 1...16 {let f=Double(i)/16;event(.leftMouseDragged,n[0]+(n[2]-n[0])*f,n[1]+(n[3]-n[1])*f);usleep(90000)}
event(.leftMouseUp,n[2],n[3]);usleep(300000)
