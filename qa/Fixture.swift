import AppKit
let app=NSApplication.shared
app.setActivationPolicy(.regular)
NSWindow.allowsAutomaticWindowTabbing=true
let main=NSMenu()
let appItem=NSMenuItem();let appMenu=NSMenu();appMenu.addItem(withTitle:"Quit PanePilot QA",action:#selector(NSApplication.terminate(_:)),keyEquivalent:"q");appItem.submenu=appMenu;main.addItem(appItem)
let item=NSMenuItem(title:"Window",action:nil,keyEquivalent:"");let wm=NSMenu(title:"Window");wm.addItem(withTitle:"Merge All Windows",action:#selector(NSWindow.mergeAllWindows(_:)),keyEquivalent:"");wm.addItem(withTitle:"Move Tab to New Window",action:#selector(NSWindow.moveTabToNewWindow(_:)),keyEquivalent:"");item.submenu=wm;main.addItem(item);app.windowsMenu=wm;app.mainMenu=main
var windows:[NSWindow]=[]
for i in 0..<3 {let w=NSWindow(contentRect:NSRect(x:120+i*100,y:170+i*80,width:520,height:360),styleMask:[.titled,.closable,.resizable,.miniaturizable],backing:.buffered,defer:false);w.title="QA Window \(i+1)";w.tabbingMode = .disallowed;w.tabbingIdentifier="PanePilotQA";w.isReleasedWhenClosed=false
let text=NSTextField(labelWithString:"PanePilot acceptance fixture \(i+1)");text.frame=NSRect(x:30,y:260,width:420,height:40);w.contentView!.addSubview(text);w.makeKeyAndOrderFront(nil);windows.append(w)}
for w in windows { w.tabbingMode = .preferred };app.activate(ignoringOtherApps:true);app.run()
