package dui.host;

import android.content.res.Configuration;
import android.os.LocaleList;
import android.view.ViewGroup;
import android.widget.CalendarView;
import android.widget.DatePicker;
import android.widget.FrameLayout;
import android.widget.NumberPicker;
import android.widget.TimePicker;
import com.android.layoutlib.bridge.impl.RenderAction;
import java.util.Calendar;
import java.util.List;
import java.util.Locale;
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

  /** A picker made of wheels, which only an attribute of the layout asks for. */
  private static android.view.View wheels(android.content.Context context, String view, String mode) {
    return LayoutCases.view(context, "<" + view + " xmlns:android=\"http://schemas.android.com/apk/res/android\" "
        + "android:layout_width=\"wrap_content\" android:layout_height=\"wrap_content\" " + mode + "/>");
  }

  /**
   * The wheels of a date in the order of a language. The view asks for the default of the process,
   * which layoutlib answers from the configuration of the page.
   */
  private static Spec dateWheels(Locale language) {
    return new Spec("date-picker", "android.widget.DatePicker", (context, states) -> {
      Configuration page = RenderAction.getCurrentContext().getConfiguration();
      LocaleList usual = page.getLocales();
      page.setLocale(language);
      try {
        DatePicker picker = (DatePicker) wheels(context, "DatePicker", "android:datePickerMode=\"spinner\" android:calendarViewShown=\"false\"");
        picker.updateDate(YEAR, Calendar.APRIL, DAY);
        return picker;
      } finally {
        page.setLocales(usual);
      }
    }).variant("spinner").slot("month", "Mar", "Apr", "May").slot("day", "14", "15", "16").slot("year", "2025", "2026", "2027")
        .number("month-row", 1).number("day-row", 1).number("year-row", 1);
  }

  private static Spec timeWheels(boolean whole) {
    Spec spec = new Spec("time-picker", "android.widget.TimePicker", (context, states) -> {
      TimePicker picker = (TimePicker) wheels(context, "TimePicker", "android:timePickerMode=\"spinner\"");
      picker.setIs24HourView(whole);
      picker.setHour(HOUR);
      picker.setMinute(MINUTE);
      return picker;
    }).variant("spinner").slot("minute", "40", "41", "42").number("hour-row", 1).number("minute-row", 1);
    return whole ? spec.form("twenty-four").slot("hour", "08", "09", "10") : spec.slot("hour", "8", "9", "10").slot("period", "AM", "PM").number("period-row", 0);
  }

  static List<Spec> all() {
    return Stream.of(number(), calendar(), date(), time(false), time(true), dateWheels(Locale.US), dateWheels(Locale.UK).form("day-first").number("day-place", 0).number("month-place", 1).number("year-place", 2), timeWheels(false), timeWheels(true)).toList();
  }
}
