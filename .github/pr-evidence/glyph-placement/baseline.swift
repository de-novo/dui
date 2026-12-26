import AppKit
import QuartzCore
import CoreText

// Compare baselines and weight without a line break, a clip, or any truncation.
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let manager = NSLayoutManager()
let sample = "Hpmx I 28"
let reference: CGFloat = 45
struct Ink {
    let mass: Double
    let y: Double
    let pixels: Data
}
func ink(_ scale: Int, _ paint: (CGContext) -> Void) -> Ink {
    let w = 320 * scale, h = 72 * scale
    let g = CGContext(data:nil,width:w,height:h,bitsPerComponent:8,bytesPerRow:w*4,
        space:space,bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue)!
    g.scaleBy(x:CGFloat(scale), y:CGFloat(scale))
    g.setFillColor(NSColor.white.cgColor)
    g.fill(CGRect(x:0,y:0,width:320,height:72))
    paint(g)
    let pixels=Data(bytes:g.data!,count:w*h*4)
    var mass=0.0, moment=0.0
    for y in 0..<h {
        for x in 0..<w {
            let value=Double(255-pixels[4*(y*w+x)])
            mass+=value
            moment+=Double(y)*value
        }
    }
    precondition(mass>0)
    return Ink(mass:mass, y:moment/mass/Double(scale), pixels:pixels)
}
print("font pt scale ascent descent leading layoutBaseline empirical plainRatio smoothRatio quantizationEqual")
for name in ["Courier","Helvetica","Times-Roman","Menlo-Regular","ArialMT"] {
 for point in [16,23,30,37] {
  let size=CGFloat(point)
  guard let font=NSFont(name:name,size:size) else { continue }
  let ct=CTFontCreateWithName(font.fontName as CFString,size,nil)
  let text=NSAttributedString(string:sample,attributes:[.font:font,.foregroundColor:NSColor.black])
  let line=CTLineCreateWithAttributedString(text)
  for s in [1,2] {
   func layer(_ quantization: Bool) -> Ink {
    ink(s) { g in
     let l=CATextLayer()
     l.frame=CGRect(x:0,y:0,width:320,height:72)
     l.contentsScale=CGFloat(s)
     l.font=font
     l.fontSize=size
     l.string=sample
     l.foregroundColor=NSColor.black.cgColor
     l.isWrapped=false
     l.truncationMode = .none
     l.allowsFontSubpixelQuantization=quantization
     l.render(in:g)
    }
   }
   func draw(_ smooth: Bool) -> Ink {
    ink(s) { g in
     g.setAllowsFontSmoothing(smooth)
     g.setShouldSmoothFonts(smooth)
     g.textMatrix = .identity
     g.textPosition=CGPoint(x:0,y:72-reference)
     CTLineDraw(line,g)
    }
   }
   let native=layer(false), plain=draw(false), smooth=draw(true)
   let top=Double(reference)+native.y-plain.y
   print(font.fontName,point,s,CTFontGetAscent(ct),CTFontGetDescent(ct),CTFontGetLeading(ct),
         manager.defaultBaselineOffset(for:font),top,plain.mass/native.mass,smooth.mass/native.mass,native.pixels==layer(true).pixels)
  }
 }
}
