// The viewport, the screen and the media features of this execution.
import { state } from '../host/artifacts.mjs';
import { height, width } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';

export const preferredColorScheme = state.media?.['prefers-color-scheme'] === 'dark' ? 'dark' : 'light';
// Browser APIs jsdom deliberately does not implement. These are stubs, not answers:
// observers never fire unless application code explicitly invokes its own callback.
export function installViewportGlobals() {
  define('innerWidth', width);
  define('innerHeight', height);
  // The render-web verification profile emulates one screen of the requested
  // dimensions. jsdom's zero-size Screen would disagree with the CSS cascade.
  Object.defineProperties(window.screen, {
    width: { value: width, configurable: true },
    height: { value: height, configurable: true },
  });
  if (!window.matchMedia) {
    // Standalone probes use the same baseline as MediaEnvironment::default.
    const selectedMedia = {
      'prefers-color-scheme': preferredColorScheme,
      'forced-colors': state.media?.['forced-colors'] ?? 'none',
      'prefers-contrast': state.media?.['prefers-contrast'] ?? 'no-preference',
      hover: state.media?.hover ?? 'hover',
      pointer: state.media?.pointer ?? 'fine',
      'prefers-reduced-motion': state.media?.['prefers-reduced-motion'] ?? 'no-preference',
    };
    function mediaArmMatches(arm) {
      const negate = /^not\s+/.test(arm);
      const q = arm.replace(/^(?:only|not)\s+/, '');
      let matches = !/^print(?:\s|$)/.test(q);
      for (const [, bound, axis, raw] of q.matchAll(/\(\s*(?:(min|max)-)?(?:device-)?(width|height)\s*:\s*(\d*\.?\d+)px\s*\)/g)) {
        const actual = axis === 'width' ? width : height;
        const px = Number(raw);
        matches &&= bound === 'min' ? actual >= px : bound === 'max' ? actual <= px : actual === px;
      }
      for (const [, feature, expected] of q.matchAll(/\(\s*(hover|pointer|prefers-reduced-motion|prefers-color-scheme|prefers-contrast|forced-colors)\s*(?::\s*([^()]*?))?\s*\)/g)) {
        const selected = selectedMedia[feature];
        matches &&= expected === undefined
          ? selected !== 'none' && selected !== 'no-preference'
          : selected === expected;
      }
      return negate ? !matches : matches;
    }
    define('matchMedia', (query) => {
      const matches = String(query).toLowerCase().split(',').some((arm) => mediaArmMatches(arm.trim()));
      return {
        media: query, matches, onchange: null,
        addEventListener() {}, removeEventListener() {},
        addListener() {}, removeListener() {}, dispatchEvent() { return false; },
      };
    });
  }
}
