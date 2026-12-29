// Independent SwiftUI layout and clipping. No host frames enter the model.
let ink = Color(.sRGB, red: 0, green: 96.0/255, blue: 224.0/255)
struct Corners: View {
    let solid: Bool
    let radius: CGFloat?
    var tiles: some View {
        ZStack(alignment: .topLeading) {
            if solid { ink }
            else {
                Color.clear
                ForEach([0, 16, 40], id: \.self) { step in
                    ForEach(0..<4) { i in
                        ink.frame(width: 6, height: 6)
                            .offset(x: CGFloat(i % 2 == 0 ? step : 234 - step),
                                    y: CGFloat(i < 2 ? step : 194 - step))
                    }
                }
            }
        }.frame(width: 240, height: 200).font(Font(local))
    }
    var body: some View {
        Group {
            if let radius {
                tiles.clipShape(RoundedRectangle(cornerRadius: radius, style: .circular))
            } else { tiles.clipped() }
        }.padding(20)
    }
}

@MainActor
func references() throws {
    for (name, amount) in [("given", CGFloat(40)), ("other", 88), ("omitted", nil)] {
        for solid in [true, false] {
            try save((solid ? "solid-" : "tiles-") + name, Corners(solid: solid, radius: amount))
        }
    }
    for (name, alignment) in [("start",Alignment.leading),("center",.center),("end",.trailing),
                               ("bottom",.bottomLeading),("omitted",.topLeading)] {
        for rtl in [true,false] {
            let button = ink.frame(width: 64, height: 28)
            let bar = button.frame(width: 300, height: 80, alignment: alignment)
                .environment(\.layoutDirection, rtl ? .rightToLeft : .leftToRight)
            try save((rtl ? "rtl-" : "ltr-") + name, bar)
        }
    }
    let button = Button("海辺") {}.buttonStyle(.bordered).tint(ink)
    try save("button-omitted", button)
    for (name, choice) in [("mini", ControlSize.mini), ("small", .small), ("regular", .regular),
                           ("large", .large), ("extraLarge", .extraLarge)] {
        try save("button-" + name, button.controlSize(choice))
    }
    let sheet = ScrollView([.horizontal, .vertical]) {
        ZStack(alignment: .topLeading) {
            Color.clear
            ink.frame(width: 100,height: 100).offset(x: 80,y: 60)
        }.frame(width: 280,height: 240)
    }.scrollIndicators(.hidden).frame(width: 200,height: 180)
    try save("scroll-omitted",sheet)
    try save("scroll-center",sheet.defaultScrollAnchor(.center))
    try save("scroll-end",sheet.defaultScrollAnchor(.bottomTrailing))
}

try MainActor.assumeIsolated { try references() }
