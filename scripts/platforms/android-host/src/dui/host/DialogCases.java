package dui.host;

import android.R;
import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.drawable.InsetDrawable;
import android.util.TypedValue;
import android.view.ContextThemeWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import android.widget.BaseAdapter;
import android.widget.CheckedTextView;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import com.android.internal.app.AlertController.RecycleListView;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

/**
 * Dialogs: an alert, and those that a preference row and a spinner open. The host has no window
 * manager, so a case puts the layout of an alert dialog, filled as the framework's own controller
 * fills it, into a view with the background and the height that the theme gives the window.
 */
final class DialogCases {
  private static final int WIDTH = 312;
  private static final String[] CHOICES = {"First", "Second"};

  private DialogCases() {}

  private static int resource(Context context, int attribute) {
    TypedValue value = new TypedValue();
    context.getTheme().resolveAttribute(attribute, value, true);
    return value.resourceId;
  }

  /** A layout that the framework keeps to itself, by its name. */
  private static int layout(Context context, String name) {
    return context.getResources().getIdentifier(name, "layout", "android");
  }

  private static Object action(String text) {
    Map<String, Object> piece = new LinkedHashMap<>(Piece.control("button", "label", text));
    piece.put("variant", "button-bar");
    return piece;
  }

  private static void show(View dialog, int id, String text) {
    TextView view = dialog.findViewById(id);
    if (text == null) {
      view.setVisibility(View.GONE);
      return;
    }
    view.setText(text);
    view.setVisibility(View.VISIBLE);
  }

  /** What a dialog shows between its title and its buttons. */
  private interface Content {
    void fill(Context context, View dialog, boolean hasButtons);
  }

  private static Spec dialog(String source, boolean hasIcon, String no, String yes, Content content) {
    Spec spec = new Spec("alert-dialog", source, (context, states) -> {
      Context themed = new ContextThemeWrapper(context, resource(context, R.attr.alertDialogTheme));
      TypedArray style = themed.obtainStyledAttributes(null, new int[] {R.attr.layout}, R.attr.alertDialogStyle, 0);
      ViewGroup dialog = (ViewGroup) LayoutInflater.from(themed).inflate(style.getResourceId(0, 0), new FrameLayout(themed), false);
      ImageView icon = dialog.findViewById(R.id.icon);
      if (hasIcon) icon.setImageDrawable(Piece.icon(themed, 32));
      else icon.setVisibility(View.GONE);
      show(dialog, com.android.internal.R.id.alertTitle, "Title");
      show(dialog, R.id.button1, yes);
      show(dialog, R.id.button2, no);
      show(dialog, R.id.button3, null);
      if (no == null && yes == null) dialog.findViewById(com.android.internal.R.id.buttonPanel).setVisibility(View.GONE);
      content.fill(themed, dialog, no != null || yes != null);
      FrameLayout window = new FrameLayout(themed);
      window.addView(dialog);
      // The window is larger than what it shows by the room around the shape of its background.
      window.setBackground(((InsetDrawable) themed.getDrawable(resource(themed, R.attr.windowBackground))).getDrawable());
      window.setElevation(themed.obtainStyledAttributes(new int[] {R.attr.windowElevation}).getDimension(0, 0));
      return window;
    }).slot("title", "Title").given(WIDTH, null);
    if (hasIcon) spec.slot("icon", Piece.icon(32));
    Object[] actions = Stream.of(no == null ? "" : no, yes == null ? "" : yes).filter(text -> !text.isEmpty()).map(DialogCases::action).toArray();
    return actions.length == 0 ? spec : spec.slot("actions", actions);
  }

  /** The room that stands under a title with nothing of the application's below it. */
  private static void divide(View dialog) {
    View divider = dialog.findViewById(com.android.internal.R.id.titleDividerNoCustom);
    if (divider != null) divider.setVisibility(View.VISIBLE);
  }

  private static void message(Context context, View dialog, boolean hasButtons) {
    dialog.findViewById(com.android.internal.R.id.customPanel).setVisibility(View.GONE);
    divide(dialog);
    show(dialog, R.id.message, "Text");
  }

  /** The dialog of an EditTextPreference: its message and its field in a layout of their own. */
  private static void field(Context context, View dialog, boolean hasButtons) {
    dialog.findViewById(com.android.internal.R.id.contentPanel).setVisibility(View.GONE);
    TypedArray style = context.obtainStyledAttributes(null, new int[] {R.attr.dialogLayout}, R.attr.editTextPreferenceStyle, 0);
    View inside = LayoutInflater.from(context).inflate(style.getResourceId(0, 0), null);
    show(inside, com.android.internal.R.id.message, "Text");
    EditText field = new EditText(context);
    field.setText("Value");
    field.setCursorVisible(false);
    ((LinearLayout) inside.findViewById(com.android.internal.R.id.edittext_container)).addView(field, LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
    ((FrameLayout) dialog.findViewById(R.id.custom)).addView(inside, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
  }

  private static CheckedTextView choice(Context context, String layout, String text, boolean isChecked) {
    CheckedTextView row = (CheckedTextView) LayoutInflater.from(context).inflate(layout(context, layout), new FrameLayout(context), false);
    row.setText(text);
    row.setChecked(isChecked);
    return row;
  }

  /** A list with one choice, in rows of this layout. */
  private static Content choices(String layout) {
    return (context, dialog, hasButtons) -> {
      dialog.findViewById(com.android.internal.R.id.customPanel).setVisibility(View.GONE);
      divide(dialog);
      View scroll = dialog.findViewById(com.android.internal.R.id.scrollView);
      ViewGroup panel = (ViewGroup) scroll.getParent();
      panel.removeView(scroll);
      RecycleListView list = (RecycleListView) LayoutInflater.from(context).inflate(layout(context, "select_dialog_material"), null);
      list.setAdapter(new BaseAdapter() {
        @Override
        public int getCount() {
          return CHOICES.length;
        }

        @Override
        public Object getItem(int at) {
          return CHOICES[at];
        }

        @Override
        public long getItemId(int at) {
          return at;
        }

        @Override
        public View getView(int at, View old, ViewGroup parent) {
          return choice(context, layout, CHOICES[at], at == 0);
        }
      });
      list.setHasDecor(true, hasButtons);
      panel.addView(list, 0, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
    };
  }

  private static Object choice(String text, String... states) {
    Map<String, Object> piece = new LinkedHashMap<>(Piece.control("list-row", "title", text));
    piece.put("variant", "choice");
    if (states.length > 0) piece.put("states", List.of(states));
    return piece;
  }

  private static Spec row(String... states) {
    return new Spec("list-row", "@android:layout/select_dialog_singlechoice_material", (context, all) ->
        choice(new ContextThemeWrapper(context, resource(context, R.attr.alertDialogTheme)), "select_dialog_singlechoice_material", "Row", all.contains("checked"))).variant("choice").slot("title", "Row").given(WIDTH, null).states(states);
  }

  static List<Spec> all() {
    // The field is as wide as the box of the dialog around it: 20 points from its sides.
    Map<String, Object> field = new LinkedHashMap<>(Piece.control("text-field", "text", "Value"));
    field.put("width", WIDTH - 2 * 20);
    return Stream.of(
        dialog("android.app.AlertDialog", false, "Cancel", "OK", DialogCases::message).slot("text", "Text"),
        dialog("android.preference.EditTextPreference dialog", true, "Cancel", "OK", DialogCases::field).variant("field").slot("text", "Text").slot("content", field),
        dialog("android.preference.ListPreference dialog", false, "Cancel", null, choices("select_dialog_singlechoice_material")).variant("choices").slot("content", choice("First", "checked"), choice("Second")),
        dialog("android.widget.Spinner dialog", false, null, null, choices("simple_spinner_dropdown_item")).variant("choices").form("spinner").slot("content", WindowCases.row("spinner", "First"), WindowCases.row("spinner", "Second")),
        row("", "checked"))
        .toList();
  }
}
