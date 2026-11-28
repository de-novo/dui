package sh.dui.listnav

import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.fragment.app.Fragment
import androidx.navigation.fragment.NavHostFragment

/** Paints the current graph label. The destination argument is stored on the view and is not drawn. */
class RouteFragment : Fragment() {
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val root = FrameLayout(requireContext())
        root.layoutParams = ViewGroup.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.MATCH_PARENT,
        )
        return root
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        val label = NavHostFragment.findNavController(this).currentDestination?.label?.toString() ?: "inbox"
        val root = view as FrameLayout
        root.setBackgroundColor(routeColor(label))
        root.setTag(R.id.route_label, label)
        root.removeAllViews()
        val mark = View(requireContext())
        mark.setBackgroundColor(Color.WHITE)
        val params = FrameLayout.LayoutParams(dp(16), dp(16))
        when (label) {
            "archive" -> {
                params.gravity = Gravity.TOP or Gravity.START
                params.leftMargin = dp(4)
                params.topMargin = dp(4)
            }
            "other" -> {
                params.gravity = Gravity.BOTTOM or Gravity.END
                params.rightMargin = dp(4)
                params.bottomMargin = dp(4)
            }
            else -> {
                params.gravity = Gravity.TOP or Gravity.START
                params.leftMargin = dp(4)
                params.topMargin = dp(70)
            }
        }
        root.addView(mark, params)
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt().coerceAtLeast(1)

    companion object {
        fun routeColor(label: String): Int = when (label) {
            "archive" -> Color.parseColor("#16745c")
            "other" -> Color.parseColor("#1d4e89")
            else -> Color.parseColor("#921c36")
        }
    }
}
