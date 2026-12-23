package dui.host;

import android.R;
import android.widget.ArrayAdapter;
import android.widget.AutoCompleteTextView;
import android.widget.Chronometer;
import android.widget.EditText;
import android.widget.SearchView;
import android.widget.Spinner;
import android.widget.TextView;
import java.util.List;
import java.util.stream.Stream;

/** Views that show or take a text. */
final class FieldCases {
  private static final int WIDTH = 200;

  private FieldCases() {}

  private static Spec field(String kind, String name, boolean filled) {
    Spec spec = new Spec(kind, "android.widget." + name, (context, states) -> {
      EditText field = kind.equals("text-field") ? new EditText(context) : new AutoCompleteTextView(context);
      if (filled) field.setText("Text");
      else field.setHint("Hint");
      // The caret blinks; a picture shows one moment without it.
      field.setCursorVisible(false);
      return field;
    }).given(WIDTH, null).states("", "disabled", "focused");
    return filled ? spec.text("string", "Text") : spec.form("hint").text("placeholder", "Hint");
  }

  private static Spec search(boolean open, String query) {
    Spec spec = new Spec("search-field", "android.widget.SearchView", (context, states) -> {
      SearchView search = new SearchView(context);
      search.setIconifiedByDefault(!open);
      search.setQueryHint("Search");
      if (query != null) search.setQuery(query, false);
      return search;
    });
    if (!open) return spec.form("icon");
    spec.given(WIDTH, null).states("expanded");
    return query == null ? spec.text("placeholder", "Search") : spec.form("query").text("string", query);
  }

  private static Spec spinner() {
    return new Spec("drop-down-list", "android.widget.Spinner", (context, states) -> {
      Spinner spinner = new Spinner(context);
      spinner.setAdapter(new ArrayAdapter<>(context, R.layout.simple_spinner_item, new String[] {"Item"}));
      return spinner;
    }).text("string", "Item").states("", "disabled", "pressed", "focused");
  }

  private static Spec label(String form, String source, String text, java.util.function.Function<android.content.Context, TextView> make) {
    return new Spec("text-label", source, (context, states) -> {
      TextView label = make.apply(context);
      label.setText(text);
      return label;
    }).form(form).text("string", text);
  }

  static List<Spec> all() {
    return Stream.of(
        field("text-field", "EditText", true),
        field("text-field", "EditText", false),
        field("autocomplete-field", "AutoCompleteTextView", true),
        search(false, null),
        search(true, null),
        search(true, "Text"),
        spinner(),
        label(null, "android.widget.TextView", "Label", TextView::new).states("", "disabled"),
        label(null, "android.widget.Chronometer", "00:00", Chronometer::new).variant("primary"))
        .toList();
  }
}
