// The pictures that an application gives the pages of a `UIPageControl` in place of their dots. The
// shown page takes the first one that there is: its own one while it is shown, the one for whichever
// page is shown, its own one, and the one for every page (UIPageControl.h). A picture for the shown
// page takes the room of the usual one, measured in the iPhone's runtime (iOS 26.5).
import { overlay } from "./overlays.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const DOT = { control: { kind: "page-dot" } };

/** The picture that the application gave this page alone, or `undefined`. */
const ofPage = (pictures = [], page) => pictures.find(({ at }) => at === page)?.value ?? undefined;

const FULL = [["width", "100%"], ["height", "100%"], ["replacedContentFit", "fill"]];
/** The picture of the shown page in the room of the one that the page has otherwise. */
function inRoomOf(usual, current) {
  const picture = { ...current, declares: FULL };
  if (usual == null) return { control: { ...DOT.control }, slots: { content: [picture] } };
  const hidden = { ...usual, declares: [...(usual.declares ?? []), ["visibility", "hidden"]] };
  return { type: "stack", declares: [["position", "relative"]], children: [hidden, overlay("over", [picture])] };
}

export const pagePictureActions = {
  // `pagePictures` names the arguments with the number of pages and the place of the shown one.
  pagePictures(found, _, { rule, given }) {
    const { count, index } = rule.pagePictures;
    const [pages, shown] = [given[count], given[index] ?? 0];
    if (!Number.isInteger(pages)) return false;
    const { preferredIndicatorImage: every, indicatorImages, preferredCurrentPageIndicatorImage: current, currentPageIndicatorImages } = given;
    const pictures = Array.from({ length: pages }, (_, page) => {
      const usual = ofPage(indicatorImages, page) ?? every;
      const own = page === shown ? (ofPage(currentPageIndicatorImages, page) ?? current) : undefined;
      if ([usual, own].some((one) => one != null && !isNode(one))) return NaN;
      return own == null ? usual : inRoomOf(usual, own);
    });
    if (pictures.some(Number.isNaN)) return false;
    if (pictures.some((one) => one != null)) found.slots.content = pictures.map((one) => one ?? DOT);
  },
};
