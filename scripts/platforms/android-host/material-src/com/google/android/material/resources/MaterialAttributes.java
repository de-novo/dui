package com.google.android.material.resources;

import android.content.Context;
import android.content.res.Resources;
import android.util.TypedValue;
import android.view.View;
import com.google.android.material.R;

/**
 * How the library reads a value of a theme. This class stands in front of the library's own of
 * that name for one reason: a device puts the number of a style into {@link TypedValue#data} and
 * the bridge answers it in {@code resourceId} alone, so the pickers would find no style.
 */
public final class MaterialAttributes {
  private MaterialAttributes() {}

  public static TypedValue resolve(Resources.Theme theme, int attribute) {
    TypedValue found = new TypedValue();
    if (!theme.resolveAttribute(attribute, found, true)) return null;
    if (found.type == TypedValue.TYPE_NULL) found.data = found.resourceId;
    return found;
  }

  public static TypedValue resolve(Context context, int attribute) {
    return resolve(context.getTheme(), attribute);
  }

  public static TypedValue resolveTypedValueOrThrow(Context context, int attribute, String asker) {
    TypedValue found = resolve(context, attribute);
    if (found == null) throw new IllegalArgumentException(asker + " needs " + context.getResources().getResourceName(attribute));
    return found;
  }

  public static TypedValue resolveTypedValueOrThrow(View view, int attribute) {
    return resolveTypedValueOrThrow(view.getContext(), attribute, view.getClass().getName());
  }

  public static int resolveOrThrow(Context context, int attribute, String asker) {
    return resolveTypedValueOrThrow(context, attribute, asker).data;
  }

  public static int resolveOrThrow(View view, int attribute) {
    return resolveTypedValueOrThrow(view, attribute).data;
  }

  public static boolean resolveBooleanOrThrow(Context context, int attribute, String asker) {
    return resolveOrThrow(context, attribute, asker) != 0;
  }

  public static boolean resolveBoolean(Resources.Theme theme, int attribute, boolean otherwise) {
    TypedValue found = resolve(theme, attribute);
    return found != null && found.type == TypedValue.TYPE_INT_BOOLEAN ? found.data != 0 : otherwise;
  }

  public static boolean resolveBoolean(Context context, int attribute, boolean otherwise) {
    return resolveBoolean(context.getTheme(), attribute, otherwise);
  }

  public static int resolveInteger(Resources.Theme theme, int attribute, int otherwise) {
    TypedValue found = resolve(theme, attribute);
    return found != null && found.type == TypedValue.TYPE_INT_DEC ? found.data : otherwise;
  }

  public static int resolveInteger(Context context, int attribute, int otherwise) {
    return resolveInteger(context.getTheme(), attribute, otherwise);
  }

  public static float resolveDimension(Resources.Theme theme, int attribute, float otherwise) {
    TypedValue found = resolve(theme, attribute);
    return found != null && found.type == TypedValue.TYPE_DIMENSION ? found.getDimension(theme.getResources().getDisplayMetrics()) : otherwise;
  }

  public static int resolveDimension(Context context, int attribute, int otherwise) {
    float found = resolveDimension(context.getTheme(), attribute, Float.NaN);
    return Float.isNaN(found) ? (int) context.getResources().getDimension(otherwise) : (int) found;
  }

  public static int resolveMinimumAccessibleTouchTarget(Context context) {
    return resolveDimension(context, R.attr.minTouchTargetSize, R.dimen.mtrl_min_touch_target_size);
  }
}
