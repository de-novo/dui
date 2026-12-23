package dui.host;

import android.content.Context;
import android.graphics.drawable.Drawable;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import androidx.core.util.Pair;
import com.google.android.material.R;
import com.google.android.material.datepicker.CalendarConstraints;
import com.google.android.material.datepicker.MaterialDatePicker;
import com.google.android.material.shape.MaterialShapeDrawable;
import com.google.android.material.textfield.TextInputLayout;
import com.google.android.material.timepicker.MaterialTimePicker;
import com.google.android.material.timepicker.TimeFormat;
import java.time.LocalDate;
import java.time.ZoneOffset;
import java.util.Locale;
import java.util.stream.IntStream;
import java.util.stream.Stream;

/** The pickers of Material Components, which are fragments of a dialog. */
final class MaterialPickers {
  private static final String PLACE = "com.google.android.material.datepicker.MaterialDatePicker";
  private static final String CLOCK = "com.google.android.material.timepicker.MaterialTimePicker";
  private static final long FIRST = day(1);
  private static final int CHOSEN = 10;
  private static final int LAST = 16;
  private static final int SCREEN_WIDTH = 360;
  private static final int SCREEN_HEIGHT = 640;
  private static final int YEARS_HEIGHT = 564;
  private static final int CURRENT = 2026;
  /** The list opens at the row of the chosen year and has room for seven. */
  private static final int FIRST_YEAR = 2023;
  private static final int SHOWN_YEARS = 21;

  private MaterialPickers() {}

  /** A day of January 2025, which starts on a Wednesday. */
  private static long day(int number) {
    return LocalDate.of(2025, 1, number).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli();
  }

  private static MaterialDatePicker.Builder<?> builder(boolean range, boolean chosen) {
    if (!range) {
      MaterialDatePicker.Builder<Long> one = MaterialDatePicker.Builder.datePicker();
      return chosen ? one.setSelection(day(CHOSEN)) : one;
    }
    MaterialDatePicker.Builder<Pair<Long, Long>> two = MaterialDatePicker.Builder.dateRangePicker();
    return chosen ? two.setSelection(Pair.create(day(CHOSEN), day(LAST))) : two;
  }

  /** The dialog's own window gives the picker its ground. */
  private static View picker(Context context, boolean range, boolean typed, boolean chosen) {
    MaterialDatePicker<?> picker = builder(range, chosen)
        .setInputMode(typed ? MaterialDatePicker.INPUT_MODE_TEXT : MaterialDatePicker.INPUT_MODE_CALENDAR)
        .setCalendarConstraints(new CalendarConstraints.Builder().setOpenAt(FIRST).build())
        .build();
    picker.setShowsDialog(false);
    View view = Fragments.view(context, picker);
    picker.onCreateDialog(null);
    Hidden.call(picker, "startPickerFragment");
    // The picker of a range fills the screen of a phone, which leaves no place for a shadow.
    return window(view, (Drawable) Hidden.read(picker, "background"), !range);
  }

  private static View time(Context context, int format, boolean typed, boolean minutes, int hour, int minute) {
    MaterialTimePicker picker = new MaterialTimePicker.Builder().setTimeFormat(format).setHour(hour).setMinute(minute)
        .setInputMode(typed ? MaterialTimePicker.INPUT_MODE_KEYBOARD : MaterialTimePicker.INPUT_MODE_CLOCK).build();
    picker.setShowsDialog(false);
    View view = Fragments.view(context, picker);
    if (minutes) view.findViewById(R.id.material_minute_tv).performClick();
    return window(view, picker.onCreateDialog(null).getWindow().getDecorView().getBackground(), true);
  }

  private static View window(View view, Drawable ground, boolean raised) {
    FrameLayout window = new FrameLayout(view.getContext());
    if (view.getParent() instanceof ViewGroup parent) parent.removeView(view);
    window.addView(view);
    window.setBackground(ground);
    if (raised) window.setElevation(((MaterialShapeDrawable) ground).getElevation());
    settle(window);
    return window;
  }

  /** The label of a field starts to move when the picker fills the field in; here it is at its end at once. */
  private static void settle(ViewGroup view) {
    for (int at = 0; at < view.getChildCount(); at++) {
      if (view.getChildAt(at) instanceof TextInputLayout field) {
        CharSequence text = field.getEditText().getText().toString();
        field.setHintAnimationEnabled(false);
        field.getEditText().setText("");
        field.getEditText().setText(text);
      } else if (view.getChildAt(at) instanceof ViewGroup inside) settle(inside);
    }
  }

  private static Spec date(String variant, boolean range, boolean typed, boolean chosen) {
    Spec spec = new Spec("date-picker", PLACE, (context, states) -> picker(context, range, typed, chosen)).variant(variant)
        .form(chosen ? null : "empty").number("days", 31).number("firstWeekday", 3);
    if (!typed) spec.slot("month", "January 2025");
    if (chosen) spec.number("index", CHOSEN - 1).slot("headline", range ? "Jan 10 – Jan 16, 2025" : "Jan 10, 2025");
    if (chosen && range) spec.number("range-end", LAST - 1);
    if (chosen && typed) spec.slot("text", "01/10/2025");
    if (chosen && typed && range) spec.slot("text-end", "01/16/2025");
    if (range && !typed) spec.number("next-days", 28).number("next-firstWeekday", 6).slot("next-month", "February 2025");
    if (range) spec.given(SCREEN_WIDTH, SCREEN_HEIGHT);
    else if (typed) spec.given(SCREEN_WIDTH, null);
    return spec;
  }

  /** The library outlines the year of today, so the year of the picture is given. */
  private static void inYear(int number) {
    long first = LocalDate.of(number, 1, 1).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli();
    Hidden.fixClock("com.google.android.material.datepicker", first);
  }

  /** The years that can be chosen, after a press on the name of the month. */
  private static Spec years() {
    return new Spec("date-picker", PLACE, (context, states) -> {
      inYear(CURRENT);
      View window = picker(context, false, false, true);
      window.findViewById(R.id.month_navigation_fragment_toggle).performClick();
      return window;
    }).variant("years").number("index", 2025 - FIRST_YEAR).number("today", CURRENT - FIRST_YEAR).slot("month", "January 2025").slot("headline", "Jan 10, 2025")
        .slot("years", IntStream.range(FIRST_YEAR, FIRST_YEAR + SHOWN_YEARS).mapToObj(Integer::toString).toArray()).given(SCREEN_WIDTH, YEARS_HEIGHT);
  }

  private static Spec clock(String kind, String variant, boolean typed, boolean minutes, int hour, int minute) {
    boolean whole = "twenty-four".equals(variant);
    int shown = whole || hour <= 12 ? hour : hour - 12;
    return new Spec(kind, CLOCK, (context, states) -> time(context, whole ? TimeFormat.CLOCK_24H : TimeFormat.CLOCK_12H, typed, minutes, hour, minute)).variant(variant)
        .number("hour", shown).number("minute", minute).slot("hour", digits(shown)).slot("minute", digits(minute));
  }

  private static String digits(int number) {
    return String.format(Locale.ROOT, "%02d", number);
  }

  private static Stream<Spec> clocks() {
    return Stream.of(false, true).flatMap(typed -> {
      String kind = typed ? "time-input" : "time-picker";
      return Stream.of(clock(kind, null, typed, false, 9, 30), clock(kind, "pm", typed, false, 21, 30), clock(kind, "twenty-four", typed, false, 19, 5));
    });
  }

  /** The buttons of the pickers under a pointer, a finger and the focus. */
  private static Stream<Spec> touched() {
    return Stream.of(
        date(null, false, false, true).touched("toggle", R.id.mtrl_picker_header_toggle), date(null, false, false, true).touched("month", R.id.month_navigation_fragment_toggle), date(null, false, false, true).touched("previous", R.id.month_navigation_previous), date(null, false, false, true).touched("next", R.id.month_navigation_next),
        clock("time-picker", null, false, false, 9, 30).touched("toggle", R.id.material_timepicker_mode_button), clock("time-picker", null, false, false, 9, 30).touched("hour", R.id.material_hour_tv), clock("time-picker", null, false, false, 9, 30).touched("minute", R.id.material_minute_tv),
        clock("time-picker", null, false, false, 9, 30).touched("am", R.id.material_clock_period_am_button), clock("time-picker", null, false, false, 9, 30).touched("pm", R.id.material_clock_period_pm_button))
        .map(one -> one.states("hovered", "pressed", "focused"));
  }

  static Stream<Spec> all() {
    return Stream.of(dates(), Stream.of(years()), clocks(), Stream.of(clock("time-picker", null, false, true, 9, 30).form("minutes").number("minute-dial", 1)), touched()).flatMap(one -> one);
  }

  private static Stream<Spec> dates() {
    return Stream.of(true, false).flatMap(chosen -> Stream.of(date(null, false, false, chosen), date("input", false, true, chosen), date("range", true, false, chosen), date("range-input", true, true, chosen)));
  }
}
