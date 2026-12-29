// Moves the viewport over the whole document so intersections are observed.
import { xpath } from '../host/paths.mts';
import { height, liveResizeEnabled } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { hostTaskBoundary } from '../host/task-boundary.mjs';
import { drainVirtualTimers } from '../report/time-snapshot.mjs';
import { intersectionObservers } from './intersection-observer.mjs';
import { currentRectangle } from './live-rectangles.mjs';
import { movedIntersections } from './reused-layouts.mjs';
import { pageScrollExtent, sweepViewportTo } from './scrolling.mjs';

export async function scrollViewportThrough() {
  if (!intersectionObservers.size) return { scrolled: false, positions: 0, scrollHeight: 0 };
  // Late timers can make the final document lose the boxes that caused
  // those timers. Plan the sweep from the pre-scroll document instead.
  const root = window.document.documentElement;
  const checkpoint = liveResizeEnabled && movedIntersections.size && root
    ? currentRectangle(root, xpath(root), 'extent') : null;
  const scrollHeight = checkpoint ?? pageScrollExtent('y', 'height');
  const maximum = Math.max(0, scrollHeight - height);
  if (maximum <= 0) return { scrolled: false, positions: 0, scrollHeight };
  const step = Math.max(200, Math.floor(height / 2));
  let positions = 0;
  for (let y = 0; y < maximum; y += step) {
    sweepViewportTo(y);
    positions += 1;
    await drainVirtualTimers(64);
    await hostTaskBoundary();
  }
  sweepViewportTo(maximum);
  positions += 1;
  await drainVirtualTimers(64);
  await hostTaskBoundary();
  sweepViewportTo(0);
  await drainVirtualTimers(64);
  await hostTaskBoundary();
  return { scrolled: true, positions, scrollHeight };
}
