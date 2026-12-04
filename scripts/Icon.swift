import AppKit
import CoreGraphics
let accent=NSColor(srgbRed:0.98,green:0.12,blue:0.30,alpha:1)
func mark(_ ctx:CGContext,_ x:CGFloat,_ y:CGFloat,_ scale:CGFloat){
 ctx.saveGState();ctx.translateBy(x:x,y:y);ctx.scaleBy(x:scale,y:scale);ctx.setFillColor(accent.cgColor)
 for r in [CGRect(x:10,y:8,width:20,height:78),CGRect(x:38,y:57,width:46,height:29),CGRect(x:38,y:26,width:28,height:23)] {ctx.addPath(CGPath(roundedRect:r,cornerWidth:5,cornerHeight:5,transform:nil));ctx.fillPath()}
 ctx.setFillColor(NSColor.white.cgColor);ctx.move(to:CGPoint(x:65,y:46));ctx.addLine(to:CGPoint(x:65,y:9));ctx.addLine(to:CGPoint(x:75,y:19));ctx.addLine(to:CGPoint(x:84,y:8));ctx.addLine(to:CGPoint(x:91,y:14));ctx.addLine(to:CGPoint(x:81,y:25));ctx.addLine(to:CGPoint(x:96,y:29));ctx.closePath();ctx.fillPath();ctx.restoreGState()
}
let size=1024
let rep=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:size,pixelsHigh:size,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
NSGraphicsContext.saveGraphicsState();NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:rep)
NSColor(srgbRed:0.075,green:0.086,blue:0.09,alpha:1).setFill();NSBezierPath(roundedRect:NSRect(x:48,y:48,width:928,height:928),xRadius:210,yRadius:210).fill()
mark(NSGraphicsContext.current!.cgContext,125,115,8)
NSGraphicsContext.restoreGraphicsState();try rep.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:CommandLine.arguments[1]))
if CommandLine.arguments.count>2 {
 let attrs:[NSAttributedString.Key:Any]=[.font:NSFont.systemFont(ofSize:68,weight:.semibold),.foregroundColor:NSColor.white,.kern:-2.0]
 let text=NSAttributedString(string:"PanePilot",attributes:attrs)
 var bounds=CGRect(x:0,y:0,width:text.size().width+128,height:116)
 let consumer=CGDataConsumer(url:URL(fileURLWithPath:CommandLine.arguments[2]) as CFURL)!
 let pdf=CGContext(consumer:consumer,mediaBox:&bounds,nil)!
 pdf.beginPDFPage(nil);NSGraphicsContext.saveGraphicsState();NSGraphicsContext.current=NSGraphicsContext(cgContext:pdf,flipped:false)
 mark(pdf,0,8,1.02);text.draw(at:NSPoint(x:116,y:24));NSGraphicsContext.restoreGraphicsState();pdf.endPDFPage();pdf.closePDF()
}
