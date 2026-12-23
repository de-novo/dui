package dui.host;

import android.R;
import android.content.Context;
import android.view.LayoutInflater;
import android.view.View;
import android.widget.ArrayAdapter;
import android.widget.CheckedTextView;
import android.widget.FrameLayout;
import android.widget.GridView;
import android.widget.ListView;
import android.widget.TabHost;
import android.widget.TabWidget;
import android.widget.TextView;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

/** Rows, their dividers and tabs. */
final class ListCases {
  private static final int WIDTH = 240;
  private static final String[] ROWS = {"First", "Second", "Third"};

  private ListCases() {}

  private static View inflate(Context context, int layout) {
    return LayoutInflater.from(context).inflate(layout, new FrameLayout(context), false);
  }

  /** A row in no state: the list above it draws the highlight, not the row. */
  private static Spec row(String form, String name, int layout) {
    return new Spec("list-row", "@android:layout/" + name, (context, states) -> {
      View row = inflate(context, layout);
      ((TextView) row.findViewById(R.id.text1)).setText("Row");
      if (row.findViewById(R.id.text2) instanceof TextView second) second.setText("Detail");
      if (row instanceof CheckedTextView checked) checked.setChecked(states.contains("checked"));
      return row;
    }).form(form).slot("title", "Row").given(WIDTH, null);
  }

  /** A row with a checkbox at its end, which has the state of the row. */
  private static Spec multiple(String... states) {
    Map<String, Object> box = new LinkedHashMap<>(Map.of("kind", "checkbox"));
    if (states.length > 0) box.put("states", List.of(states));
    return row("multiple", "simple_list_item_multiple_choice", R.layout.simple_list_item_multiple_choice).slot("trailing", box).states(String.join(",", states));
  }

  private static Spec list() {
    return new Spec("list", "android.widget.ListView", (context, states) -> {
      ListView list = new ListView(context);
      list.setAdapter(new ArrayAdapter<>(context, R.layout.simple_list_item_1, ROWS));
      return list;
    }).slot("content", Arrays.stream(ROWS).map(text -> Piece.control("list-row", "title", text)).toArray()).given(WIDTH, 146);
  }

  private static Spec grid() {
    return new Spec("grid-list", "android.widget.GridView", (context, states) -> {
      GridView grid = new GridView(context);
      grid.setNumColumns(3);
      grid.setAdapter(new ArrayAdapter<>(context, R.layout.simple_list_item_1, ROWS));
      return grid;
    }).slot("content", Arrays.stream(ROWS).map(text -> Piece.control("list-row", "title", text)).toArray()).number("columns", 3).given(WIDTH, 48);
  }

  private static Spec divider() {
    return new Spec("divider", "?android:attr/listDivider", (context, states) -> {
      View line = new View(context);
      line.setBackground(context.obtainStyledAttributes(new int[] {R.attr.listDivider}).getDrawable(0));
      return line;
    }).given(WIDTH, 1);
  }

  /** The strip of a TabHost, whose tabs take the platform's own indicator. */
  private static Spec tabs() {
    Object[] tabs = Arrays.stream(new String[] {"One", "Two", "Three"}).map(text -> Piece.control("tab", "label", text)).toArray();
    ((Map<String, Object>) tabs[0]).put("states", List.of("selected"));
    return new Spec("tab-strip", "android.widget.TabWidget", (context, states) -> {
      View page = inflate(context, com.android.internal.R.layout.tab_content);
      TabHost host = page.findViewById(R.id.tabhost);
      host.setup();
      for (String name : new String[] {"One", "Two", "Three"}) host.addTab(host.newTabSpec(name).setIndicator(name).setContent(tag -> new View(context)));
      TabWidget strip = host.getTabWidget();
      ((android.view.ViewGroup) strip.getParent()).removeView(strip);
      return strip;
    }).slot("content", tabs).number("index", 0).given(300, null);
  }

  static List<Spec> all() {
    return Stream.of(
        row(null, "simple_list_item_1", R.layout.simple_list_item_1),
        row("two-lines", "simple_list_item_2", R.layout.simple_list_item_2).slot("supporting-text", "Detail"),
        multiple(), multiple("checked"),
        list(), grid(), divider(), tabs())
        .toList();
  }
}
