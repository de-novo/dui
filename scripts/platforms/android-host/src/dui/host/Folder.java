package dui.host;

import com.android.resources.Density;
import java.util.Arrays;
import java.util.List;

/**
 * A resource folder such as {@code drawable-night-xhdpi}: whether its qualifiers fit the screen
 * the host draws, and how well, by the order of
 * https://developer.android.com/guide/topics/resources/providing-resources#BestMatch.
 */
record Folder(String type, List<String> qualifiers) {
  /** The screen: a phone of 411 by 891 dp, upright, in English. */
  static final int WIDTH = 411;
  static final int HEIGHT = 891;
  private static final int API = 37;
  private static final int NONE = -1;

  static Folder of(String name) {
    List<String> words = Arrays.asList(name.split("-"));
    return new Folder(words.get(0), words.subList(1, words.size()));
  }

  /** The place of a qualifier in the order of the guide, and how close it comes; null: no fit. */
  private static int[] rank(String word, Screen screen) {
    if (word.equals("en") || word.equals("rUS")) return new int[] {0, 1};
    if (word.matches("sw\\d+dp")) return atMost(1, word.substring(2), WIDTH);
    if (word.matches("w\\d+dp")) return atMost(2, word.substring(1), WIDTH);
    if (word.matches("h\\d+dp")) return atMost(3, word.substring(1), HEIGHT);
    if (word.equals("port")) return new int[] {4, 1};
    if (word.equals(screen.dark() ? "night" : "notnight")) return new int[] {5, 1};
    if (word.matches("v\\d+")) return atMost(7, word.substring(1) + "dp", API);
    Density density = density(word);
    return density == null ? null : new int[] {6, closeness(density, screen.density())};
  }

  private static int[] atMost(int place, String size, int limit) {
    int asked = Integer.parseInt(size.replace("dp", ""));
    return asked <= limit ? new int[] {place, asked} : null;
  }

  /** The density a folder's bitmaps are made for, or null. */
  Density density() {
    return qualifiers.stream().map(Folder::density).filter(one -> one != null).findFirst().orElse(null);
  }

  private static Density density(String word) {
    return word.endsWith("dpi") ? Density.create(word) : null;
  }

  /** Android scales down before it scales up, so the next higher density comes first. */
  private static int closeness(Density density, Density screen) {
    if (density == Density.ANYDPI) return 10_000;
    if (density == Density.NODPI) return 1;
    int asked = density.getDpiValue();
    return asked >= screen.getDpiValue() ? 9_000 - asked : asked;
  }

  /** The rank of the folder for a screen: one number per place, or null when it does not fit. */
  int[] rank(Screen screen) {
    int[] ranks = new int[8];
    Arrays.fill(ranks, NONE);
    for (String word : qualifiers) {
      int[] one = rank(word, screen);
      if (one == null) return null;
      ranks[one[0]] = one[1];
    }
    return ranks;
  }
}
