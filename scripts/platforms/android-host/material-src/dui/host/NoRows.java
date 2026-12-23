package dui.host;

import android.view.View;
import android.view.ViewGroup;
import androidx.recyclerview.widget.RecyclerView;

/** The rows that the bridge gives every list it inflates, until the view that has the list gives its own. */
public final class NoRows extends RecyclerView.Adapter<RecyclerView.ViewHolder> {
  /** Called by the bridge. */
  public void setLayoutId(int layout) {}

  /** Called by the bridge. */
  public void setItemCount(int count) {}

  @Override
  public int getItemCount() {
    return 0;
  }

  @Override
  public RecyclerView.ViewHolder onCreateViewHolder(ViewGroup parent, int type) {
    return new RecyclerView.ViewHolder(new View(parent.getContext())) {};
  }

  @Override
  public void onBindViewHolder(RecyclerView.ViewHolder holder, int position) {}
}
