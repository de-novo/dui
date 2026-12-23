package android.os;

/**
 * layoutlib keeps the framework's class under another name, because a tool has one of its own.
 * A library compiled for Android asks for this one.
 */
public final class Build {
  public static final String BRAND = _Original_Build.BRAND;
  public static final String DEVICE = _Original_Build.DEVICE;
  public static final String FINGERPRINT = _Original_Build.FINGERPRINT;
  public static final String HARDWARE = _Original_Build.HARDWARE;
  public static final String ID = _Original_Build.ID;
  public static final String MANUFACTURER = _Original_Build.MANUFACTURER;
  public static final String MODEL = _Original_Build.MODEL;
  public static final String PRODUCT = _Original_Build.PRODUCT;
  public static final String TAGS = _Original_Build.TAGS;
  public static final String TYPE = _Original_Build.TYPE;

  private Build() {}

  public static final class VERSION {
    public static final String CODENAME = _Original_Build.VERSION.CODENAME;
    public static final String RELEASE = _Original_Build.VERSION.RELEASE;
    public static final int PREVIEW_SDK_INT = _Original_Build.VERSION.PREVIEW_SDK_INT;
    public static final int SDK_INT = _Original_Build.VERSION.SDK_INT;

    private VERSION() {}
  }
}
