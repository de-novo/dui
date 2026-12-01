import CoreGraphics
import Foundation

// Prints the on-screen windows owned by the process id in argv[1] as JSON.
// The capture driver selects the exact GPUI fixture window from this list and
// passes its window number to `screencapture -l`.

guard CommandLine.arguments.count == 2, let targetPid = Int(CommandLine.arguments[1]) else {
  FileHandle.standardError.write(Data("usage: swift window-id.swift PID\n".utf8))
  exit(2)
}

let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
guard let rawList = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else {
  FileHandle.standardError.write(Data("CGWindowListCopyWindowInfo failed\n".utf8))
  exit(1)
}

var windows: [[String: Any]] = []
for info in rawList {
  guard let ownerPid = info[kCGWindowOwnerPID as String] as? Int,
    ownerPid == targetPid,
    let windowNumber = info[kCGWindowNumber as String] as? Int,
    let bounds = info[kCGWindowBounds as String] as? [String: Any]
  else { continue }
  windows.append([
    "id": windowNumber,
    "pid": ownerPid,
    "x": bounds["X"] as? Double ?? 0,
    "y": bounds["Y"] as? Double ?? 0,
    "width": bounds["Width"] as? Double ?? 0,
    "height": bounds["Height"] as? Double ?? 0,
    "layer": info[kCGWindowLayer as String] as? Int ?? 0,
  ])
}

let data = try JSONSerialization.data(withJSONObject: windows, options: [.sortedKeys])
FileHandle.standardOutput.write(data)
FileHandle.standardOutput.write(Data("\n".utf8))
