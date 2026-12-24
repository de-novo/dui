package dui.host;

import android.graphics.Color;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import androidx.recyclerview.widget.RecyclerView;
import com.google.android.material.carousel.MaskableFrameLayout;
import java.util.List;

/** The items of a carousel: plain grounds in the frame that the carousel cuts. */
final class Covers extends RecyclerView.Adapter<RecyclerView.ViewHolder> {
  private final List<String> colors;
  private final int width;
  private final int margin;

  Covers(List<String> colors, int width, int margin) {
    this.colors = colors;
    this.width = width;
    this.margin = margin;
  }

  @Override
  public int getItemCount() {
    return colors.size();
  }

  @Override
  public RecyclerView.ViewHolder onCreateViewHolder(ViewGroup parent, int type) {
    MaskableFrameLayout frame = (MaskableFrameLayout) Markup.view(parent.getContext(), MaskableFrameLayout.class.getName(), "app:shapeAppearance=\"?attr/shapeAppearanceCornerExtraLarge\"");
    RecyclerView.LayoutParams place = new RecyclerView.LayoutParams(width, LayoutParams.MATCH_PARENT);
    place.setMargins(margin, 0, margin, 0);
    frame.setLayoutParams(place);
    frame.addView(new View(parent.getContext()), new ViewGroup.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
    return new RecyclerView.ViewHolder(frame) {};
  }

  @Override
  public void onBindViewHolder(RecyclerView.ViewHolder holder, int position) {
    ((ViewGroup) holder.itemView).getChildAt(0).setBackgroundColor(Color.parseColor(colors.get(position)));
  }
}
