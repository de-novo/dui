// What the hosts that run an app's programs share: a refusal with its reason, the limit of the
// memory and the picture as a file. confined.mjs builds it into each of them.
//
// Exit codes: 0 done, 2 the run is refused with a reason on standard error, 3 too much memory.
import AppKit

struct Refusal: Error { let reason: String }

func refuse(_ reason: String) -> Never {
  FileHandle.standardError.write(Data(reason.utf8))
  exit(2)
}

/// Ends the process when it holds more memory than the run may use.
func watchMemory(_ limit: UInt64) {
  Thread.detachNewThread {
    while true {
      var info = task_vm_info_data_t()
      var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
      let result = withUnsafeMutablePointer(to: &info) {
        $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
          task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
        }
      }
      if result == KERN_SUCCESS && info.phys_footprint > limit { exit(3) }
      usleep(20_000)
    }
  }
}

func write(_ picture: CGContext, to path: String) throws {
  guard let pixels = picture.makeImage(),
    let png = NSBitmapImageRep(cgImage: pixels).representation(using: .png, properties: [:])
  else { throw Refusal(reason: "the picture could not be written") }
  try png.write(to: URL(fileURLWithPath: path))
}
