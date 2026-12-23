package dui.host;

import android.view.ViewGroup;
import android.widget.CalendarView;
import android.widget.DatePicker;
import android.widget.FrameLayout;
import android.widget.NumberPicker;
import android.widget.TimePicker;
import java.util.Calendar;
import java.util.List;
import java.util.TimeZone;
import java.util.stream.Stream;

/** Views that choose a number, a date or a time: 15 April 2026, 9:41. */
final class PickerCases {
  private static final int YEAR = 2026;
  private static final int DAY = 15;
  private static final int HOUR = 9;
  private static final int MINUTE = 41;

  private PickerCases() {}

  private static Spec number() {
    return new Spec("picker-wheel", "android.widget.NumberPicker", (context, states) -> {
      NumberPicker picker = new NumberPicker(context);
      picker.setMinValue(1);
      picker.setMaxValue(9);
      picker.setValue(5);
      // The view draws its lines past its edge; a parent of its size cuts them, as any does.
      FrameLayout parent = new FrameLayout(context);
      parent.addView(picker, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));
      return parent;
    }).slot("content", "1", "2", "3", "4", "5", "6", "7", "8", "9").number("index", 4).states("", "disabled");
  }

  private static Spec calendar() {
    return new Spec("calendar", "android.widget.CalendarView", (context, states) -> {
      CalendarView view = new CalendarView(context);
      Calendar day = Calendar.getInstance(TimeZone.getDefault());
      day.clear();
      day.set(YEAR, Calendar.APRIL, DAY);
      view.setDate(day.getTimeInMillis());
      return view;
    }).text("month", "April 2026").number("days", 30).number("firstWeekday", 3).number("index", DAY - 1);
  }

  private static Spec date() {
    return new Spec("date-picker", "android.widget.DatePicker", (context, states) -> {
      DatePicker picker = new DatePicker(context);
      picker.updateDate(YEAR, Calendar.APRIL, DAY);
      return picker;
    }).text("month", "April 2026").slot("year", "2026").slot("headline", "Wed, Apr 15").number("days", 30).number("firstWeekday", 3).number("index", DAY - 1);
  }

  private static Spec time(boolean whole) {
    return new Spec("time-picker", "android.widget.TimePicker", (context, states) -> {
      TimePicker picker = new TimePicker(context);
      picker.setIs24HourView(whole);
      picker.setHour(HOUR);
      picker.setMinute(MINUTE);
      return picker;
    }).variant(whole ? "twenty-four" : null).slot("hour", whole ? "09" : "9").slot("minute", "41").number("hour", HOUR).number("minute", MINUTE);
  }

  static List<Spec> all() {
    return Stream.of(number(), calendar(), date(), time(false), time(true)).toList();
  }
}
