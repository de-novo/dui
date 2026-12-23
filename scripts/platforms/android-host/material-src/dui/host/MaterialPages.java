package dui.host;

import android.content.Context;
import android.util.TypedValue;
import android.view.ViewGroup.LayoutParams;
import android.widget.FrameLayout;
import android.widget.TextView;
import androidx.recyclerview.widget.RecyclerView;
import com.google.android.material.carousel.CarouselLayoutManager;
import com.google.android.material.carousel.CarouselStrategy;
import com.google.android.material.carousel.FullScreenCarouselStrategy;
import com.google.android.material.carousel.HeroCarouselStrategy;
import com.google.android.material.carousel.MultiBrowseCarouselStrategy;
import com.google.android.material.carousel.UncontainedCarouselStrategy;
import com.google.android.material.search.SearchView;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;
import java.util.stream.Stream;

/** What takes a page or a part of it: the view of a search and the carousel. */
final class MaterialPages {
  private static final String PLACE = "com.google.android.material.";
  private static final int WIDTH = 360;
  private static final int SEARCH = 280;
  private static final int COVER = 160;
  // The room beside an item in the library's own examples.
  private static final int BESIDE = 4;
  private static final List<String> COLORS = List.of("#3366cc", "#cc6633", "#33cc66", "#6633cc", "#cc3366");

  private MaterialPages() {}

  private static Spec search(String text) {
    Spec spec = new Spec("search-view", PLACE + "search.SearchView", (context, states) -> {
      SearchView view = (SearchView) Markup.view(context, PLACE + "search.SearchView", "android:hint=\"Search\"");
      TextView result = new TextView(view.getContext());
      result.setText("Tea shops");
      view.addView(result);
      view.setAutoShowKeyboard(false);
      view.setVisible(true);
      if (text != null) view.setText(text);
      return view;
    }).variant("full-screen").form(text == null ? null : "text").slot("content", "Tea shops").given(WIDTH, SEARCH);
    return text == null ? spec.slot("placeholder", "Search") : spec.slot("text", text);
  }

  private static Spec carousel(String variant, Supplier<CarouselStrategy> strategy, int alignment, int item) {
    // Nothing cuts an item of the kind without a frame, so it is as wide as the application says.
    Object[] covers = COLORS.stream().map(color -> "uncontained".equals(variant) ? Map.of("box", Map.of("color", color, "width", item, "height", COVER)) : Map.of("cover", color)).toArray();
    return new Spec("carousel", PLACE + "carousel.CarouselLayoutManager", (context, states) -> {
      RecyclerView list = (RecyclerView) Markup.view(context, RecyclerView.class.getName(), "");
      CarouselLayoutManager manager = new CarouselLayoutManager(strategy.get());
      manager.setCarouselAlignment(alignment);
      list.setLayoutManager(manager);
      list.setAdapter(new Covers(COLORS, pixels(context, item), pixels(context, BESIDE)));
      // The view around the list cuts what is outside of it, as every view of a page does.
      FrameLayout around = new FrameLayout(context);
      around.addView(list, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
      return around;
    }).variant(variant).slot("content", covers).given(WIDTH, COVER);
  }

  private static int pixels(Context context, int length) {
    return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, length, context.getResources().getDisplayMetrics()));
  }

  static Stream<Spec> all() {
    return Stream.of(
        search(null), search("tea"),
        carousel(null, MultiBrowseCarouselStrategy::new, CarouselLayoutManager.ALIGNMENT_START, 186),
        carousel("hero", HeroCarouselStrategy::new, CarouselLayoutManager.ALIGNMENT_START, WIDTH),
        carousel("centered-hero", HeroCarouselStrategy::new, CarouselLayoutManager.ALIGNMENT_CENTER, WIDTH),
        carousel("uncontained", UncontainedCarouselStrategy::new, CarouselLayoutManager.ALIGNMENT_START, 150),
        carousel("full-screen", FullScreenCarouselStrategy::new, CarouselLayoutManager.ALIGNMENT_START, WIDTH));
  }
}
