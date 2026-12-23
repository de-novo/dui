package dui.host;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.view.LayoutInflater;
import android.view.View;
import androidx.fragment.app.Fragment;
import androidx.fragment.app.FragmentController;
import androidx.fragment.app.FragmentHostCallback;

/** Makes the view of a fragment without an activity around it. */
final class Fragments {
  private Fragments() {}

  /** The fragment is created with its view, and not started: only a window can start a dialog's. */
  static View view(Context context, Fragment fragment) {
    FragmentController controller = FragmentController.createController(new FragmentHostCallback<Context>(context, new Handler(Looper.getMainLooper()), 0) {
      @Override
      public Context onGetHost() {
        return context;
      }

      /** Each fragment puts its own factory of views into the inflater that it is given. */
      @Override
      public LayoutInflater onGetLayoutInflater() {
        return LayoutInflater.from(context).cloneInContext(context);
      }
    });
    controller.attachHost(null);
    controller.getSupportFragmentManager().beginTransaction().add(fragment, "case").commitNow();
    controller.dispatchCreate();
    controller.dispatchActivityCreated();
    return fragment.requireView();
  }
}
