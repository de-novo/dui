import AppKit
import CoreText
import QuartzCore

let font = NSFont(name: "Helvetica", size: 24)!
let attributes: [NSAttributedString.Key:Any] = [.font:font,.foregroundColor:NSColor.black]
func line(_ s: String) -> CTLine {
    CTLineCreateWithAttributedString(NSAttributedString(string:s, attributes:attributes))
}
func length(_ s: String) -> Double { CTLineGetTypographicBounds(line(s),nil,nil,nil) }
func sample(_ text:String, _ width:Int, _ mode:CATextLayerTruncationMode) -> Data {
    let g = CGContext(data:nil,width:width*2,height:100,bitsPerComponent:8,bytesPerRow:width*8,
        space:CGColorSpace(name:CGColorSpace.sRGB)!,bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue)!
    g.scaleBy(x:2,y:2)
    g.setFillColor(NSColor.white.cgColor)
    g.fill(CGRect(x:0,y:0,width:width,height:50))
    let l = CATextLayer()
    l.frame = CGRect(x:0,y:0,width:width,height:50)
    l.contentsScale = 2
    l.font = font
    l.fontSize = 24
    l.string = text
    l.foregroundColor = NSColor.black.cgColor
    l.isWrapped = false
    l.truncationMode = mode
    l.render(in:g)
    return Data(bytes:g.data!,count:width*8*100)
}
let ell = line("…")
for text in ["iiiiiiiiiiiiiiiiiiWWWWWWWWWWWWWWWWWW","WWWWWWWWWWWWWWWWWWiiiiiiiiiiiiiiiiii","Filing-a-proportional-document-in-December.txt","e\u{301}e\u{301}e\u{301}e\u{301}-long-letters-and-wide-WWW"] {
    for width in [104,120,139,163,184,205,228] {
        let room = Double(width)-length("…")
        let cut = CTLineCreateTruncatedLine(line(text),Double(width),.middle,ell)!
        let ranges = (CTLineGetGlyphRuns(cut) as! [CTRun]).map { CTRunGetStringRange($0) }
        func fit(_ budget:Double,_ tail:Bool) -> String {
            var best = ""
            for n in 1...text.count {
                let part = tail ? String(text.suffix(n)) : String(text.prefix(n))
                if length(part)>budget {break}
                best=part
            }
            return best
        }
        let suffix = fit(room/2,true)
        let balanced = fit(room/2,false)+"…"+suffix
        let greedy = fit(room-length(suffix),false)+"…"+suffix
        let native = sample(text,width,.middle)
        let spans = ranges.map{"\($0.location)+\($0.length)"}.joined(separator:",")
        let balancedHit = native == sample(balanced,width,.none)
        let greedyHit = native == sample(greedy,width,.none)
        print(text,width,spans,balanced,greedy,balancedHit,greedyHit)
    }
}
