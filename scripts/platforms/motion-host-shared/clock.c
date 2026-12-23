// The time that SwiftUI and Core Animation read in a motion host, once the host holds it. A
// recording then shows the same moments whatever else the Mac does. The host loads this library
// (`DYLD_INSERT_LIBRARIES`) for the cases that go by a time of their own.
#include <mach/mach_time.h>

double CACurrentMediaTime(void);

static double held = -1;

void motion_hold_time(double seconds) { held = seconds; }

static double current_time(void) {
  if (held >= 0) return held;
  mach_timebase_info_data_t base;
  mach_timebase_info(&base);
  return (double)mach_absolute_time() * base.numer / base.denom / 1e9;
}

__attribute__((used, section("__DATA,__interpose"))) static struct {
  const void *ours, *system;
} pair = {(const void *)current_time, (const void *)CACurrentMediaTime};
