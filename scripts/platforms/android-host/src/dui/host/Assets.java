package dui.host;

import com.android.ide.common.rendering.api.AssetRepository;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;

/** Opens the framework's own files. The host's application has no assets. */
final class Assets extends AssetRepository {
  @Override
  public boolean isSupported() {
    return true;
  }

  @Override
  public InputStream openAsset(String path, int mode) {
    return null;
  }

  @Override
  public InputStream openNonAsset(int cookie, String path, int mode) throws IOException {
    return new FileInputStream(path);
  }

  @Override
  public boolean isFileResource(String path) {
    return new File(path).isFile();
  }
}
