// Where the pictures of the panel that chooses photos (UIImagePickerController) are read, in points
// from the corner of its sheet.
const GIVEN = "Your photo library is shown here, but";
export const PHOTO_PLACES = {
  "photo-picker": {
    kind: "photo-picker",
    frame: { x: 0, y: 72, width: 402, height: 802 },
    window: [200, -4],
    slots: { title: ["Panels"] },
    texts: { fixed: ["Photos", "Collections", "Private Access to Photos", GIVEN, "can only access the items you", "select.", "Learn More…", "Location Is Included"] },
    points: { sheet: [201, 600], close: [22, 38], choice: [285, 24], chosen: [120, 24], card: [100, 198], line: [230, 185.5], tool: [34, 751] },
    marks: { cross: [27, 27, 24, 22], leave: [353, 86, 24, 22], arrow: [118, 740, 17, 20], bars: [39, 740, 26, 20], magnifier: [336, 737, 28, 28] },
    words: { photos: [126, 28, 56, 20], collections: [206, 28, 84, 20], title: [80, 89, 204, 22], told: [80, 115, 260, 20], learn: [80, 196, 106, 22], location: [137, 741, 148, 20] },
  },
};
