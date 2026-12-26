import AppKit
import QuartzCore
import CoreText

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let size: CGFloat = 30
let font = NSFont(name: "Courier", size: size)!
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let attrs: [NSAttributedString.Key:Any] = [.font:font, .foregroundColor:NSColor.black]
let sample = "Archive-2026-12-26-incoming-documents-and-attachments-from-the-research-team.pdf"
let token = CTLineCreateWithAttributedString(NSAttributedString(string:"…", attributes:attrs))
let defaults = CATextLayer()
print("SDK defaults",defaults.allowsFontSubpixelQuantization,defaults.isWrapped,defaults.truncationMode.rawValue)
var rows: [[String:Any]] = []
for (w,h) in [(390,844),(1440,920)] {
 let span = CGFloat(w - 64)
 for mode in ["short","end","middle"] {
  let text = mode == "short" ? "Hpmx I 28" : sample
  let attributed = NSAttributedString(string:text,attributes:attrs)
  let full = CTLineCreateWithAttributedString(attributed)
  let line = CTLineCreateTruncatedLine(full,Double(span),mode == "middle" ? .middle : .end,token)!
  var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
  let advance = CTLineGetTypographicBounds(line,&ascent,&descent,&leading)
  let rect = CGRect(x:0,y:0,width:span,height:52)
  let frame = CTFramesetterCreateFrame(CTFramesetterCreateWithAttributedString(attributed),CFRange(location:0,length:0),CGPath(rect:rect,transform:nil),nil)
  var origin = CGPoint.zero
  CTFrameGetLineOrigins(frame,CFRange(location:0,length:1),&origin)
  let baseline = rect.height - origin.y
  print(w,mode,ascent,descent,leading,baseline,advance,CTLineGetGlyphCount(line))
  for s in [1,2] {
   let id = "\(w)-\(mode)-\(s)"
   rows.append(["id":id,"width":w,"height":h,"mode":mode,"scale":s,"family":font.familyName!,"size":size,"text":text,"baseline":baseline,"ascent":ascent,"descent":descent,"advance":advance,"count":CTLineGetGlyphCount(line)])
   func draw(_ suffix: String, _ paint:(CGContext)->Void) throws {
    let g = CGContext(data:nil,width:w*s,height:h*s,bitsPerComponent:8,bytesPerRow:0,space:space,bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue)!
    g.scaleBy(x:CGFloat(s),y:CGFloat(s))
    g.setFillColor(NSColor.white.cgColor)
    g.fill(CGRect(x:0,y:0,width:w,height:h))
    g.translateBy(x:32,y:CGFloat(h-80)-rect.height)
    paint(g)
    let png=NSBitmapImageRep(cgImage:g.makeImage()!).representation(using:.png,properties:[:])!
    try png.write(to:out.appendingPathComponent(id+"-"+suffix+".png"))
   }
   for quantized in [false,true] {
    try draw(quantized ? "layer-auto" : "layer-exact") { g in
     let l=CATextLayer()
     l.frame=CGRect(x:32,y:80,width:span,height:52)
     l.contentsScale=CGFloat(s)
     l.font=font
     l.fontSize=size
     l.string=text
     l.foregroundColor=NSColor.black.cgColor
     l.isWrapped=false
     l.truncationMode = mode == "short" ? .none : mode == "end" ? .end : .middle
     l.allowsFontSubpixelQuantization=quantized
     l.render(in:g)
    }
    for smooth in [false,true] {
     try draw("line-"+(quantized ? "auto" : "exact")+(smooth ? "-smooth" : "-gray")) { g in
      g.setAllowsFontSubpixelPositioning(true)
      g.setShouldSubpixelPositionFonts(true)
      g.setAllowsFontSubpixelQuantization(quantized)
      g.setShouldSubpixelQuantizeFonts(quantized)
      g.setAllowsFontSmoothing(smooth)
      g.setShouldSmoothFonts(smooth)
      g.textMatrix = .identity
      g.textPosition=CGPoint(x:0,y:origin.y)
      CTLineDraw(line,g)
     }
    }
   }
  }
 }
}
try JSONSerialization.data(withJSONObject:rows,options:[.sortedKeys]).write(to:out.appendingPathComponent("facts.json"))
