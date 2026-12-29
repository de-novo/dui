@MainActor
func glass() throws {
    let backdrop = LinearGradient(colors: [.black,.white,.black], startPoint:.leading,endPoint:.trailing)
        .frame(width:320,height:160)
    let panel = Color.clear.frame(width:220,height:100)
    let shape = RoundedRectangle(cornerRadius: 18, style:.circular)
    try save("glass-red",backdrop.overlay(panel.glassEffect(.regular.tint(.red),in:shape)))
    try save("glass-blue",backdrop.overlay(panel.glassEffect(.regular.tint(.blue),in:shape)))
    try save("glass-plain",backdrop.overlay(panel.glassEffect(.regular,in:shape)))
    try save("glass-omitted",backdrop)
}
try MainActor.assumeIsolated { try glass() }
