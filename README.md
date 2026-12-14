# Element scrolling in dui

[Watch the desktop and mobile replay](scroll.mp4)

A browserless test app requests a scroll to (30, 300) inside a 100 × 40 px viewport. The content measures 120 × 150 px. Both the web renderer and the inert canvas card restore (20, 110). The dark left edge disappears and the bottom green rows become visible. The page stays at its initial position.

These frames show the two real renderers in a test harness. The screen stays unverified because the position alone cannot prove every part of its layout.

## Desktop

![Desktop scroll replay](1440-after.png)

## Mobile

![Mobile scroll replay](390-after.png)
