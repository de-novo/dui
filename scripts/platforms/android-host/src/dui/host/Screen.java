package dui.host;

import com.android.resources.Density;

/** The screen of one scene: its scheme and its pixels per dp. */
record Screen(boolean dark, int scale) {
  Density density() {
    return scale == 1 ? Density.MEDIUM : Density.XHIGH;
  }

  String scheme() {
    return dark ? "dark" : "light";
  }
}
