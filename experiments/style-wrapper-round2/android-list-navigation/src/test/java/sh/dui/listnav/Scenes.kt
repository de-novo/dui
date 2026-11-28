package sh.dui.listnav

import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.dp
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument

internal class Holder {
    var tick by mutableIntStateOf(0)
    var logicalW by mutableIntStateOf(390)
    var logicalH by mutableIntStateOf(844)
    var session by mutableIntStateOf(0)
    var mode by mutableStateOf("list")
    var listState by mutableStateOf<LazyListState?>(null)
    var nav by mutableStateOf<androidx.navigation.NavHostController?>(null)
    var navSession by mutableIntStateOf(-1)
    lateinit var rows: SnapshotStateList<Item>
    val placed = linkedMapOf<String, IntArray>()
    var seen: List<Seen> = emptyList()
}

@Composable
internal fun MeasureHost(holder: Holder) {
    key(holder.session) {
        if (holder.mode == "nav") NavStage(holder) else ListStage(holder)
    }
}

@Composable
internal fun ListStage(holder: Holder) {
    val frame = holder.tick
    val state = rememberLazyListState()
    SideEffect { holder.listState = state }
    Box(Modifier.requiredSize(holder.logicalW.dp, holder.logicalH.dp).background(if (frame < 0) Color.Black else Color.White)) {
        LazyColumn(
            state = state,
            modifier = Modifier
                .offset(8.dp, 8.dp)
                .size(100.dp, 30.dp)
                .onGloballyPositioned {
                    holder.seen = state.layoutInfo.visibleItemsInfo.map { info ->
                        Seen(info.key as String, info.index, info.offset, info.size)
                    }
                },
        ) {
            items(items = holder.rows, key = { item -> item.key }) { item ->
                Box(
                    Modifier
                        .fillMaxWidth()
                        .height(28.dp)
                        .background(Color(itemColor(item.key)))
                        .onGloballyPositioned { holder.placed[item.key] = placedRect(it.boundsInRoot()) },
                )
            }
        }
    }
}

@Composable
internal fun NavStage(holder: Holder) {
    val nav = rememberNavController()
    SideEffect {
        holder.nav = nav
        holder.navSession = holder.session
    }
    Box(Modifier.requiredSize(holder.logicalW.dp, holder.logicalH.dp).background(Color.White)) {
        NavHost(
            navController = nav,
            startDestination = "inbox",
            modifier = Modifier.offset(8.dp, 8.dp).size(160.dp, 90.dp),
            enterTransition = { EnterTransition.None },
            exitTransition = { ExitTransition.None },
            popEnterTransition = { EnterTransition.None },
            popExitTransition = { ExitTransition.None },
        ) {
            composable(
                "inbox",
                enterTransition = { EnterTransition.None },
                exitTransition = { ExitTransition.None },
                popEnterTransition = { EnterTransition.None },
                popExitTransition = { ExitTransition.None },
            ) { RouteCard("inbox") }
            composable(
                "archive/{from}",
                arguments = listOf(navArgument("from") { type = NavType.StringType }),
                enterTransition = { EnterTransition.None },
                exitTransition = { ExitTransition.None },
                popEnterTransition = { EnterTransition.None },
                popExitTransition = { ExitTransition.None },
            ) { RouteCard("archive") }
            composable(
                "other/{from}",
                arguments = listOf(navArgument("from") { type = NavType.StringType }),
                enterTransition = { EnterTransition.None },
                exitTransition = { ExitTransition.None },
                popEnterTransition = { EnterTransition.None },
                popExitTransition = { ExitTransition.None },
            ) { RouteCard("other") }
        }
    }
}

@Composable
private fun RouteCard(label: String) {
    val color = Color(RouteFragment.routeColor(label))
    Box(Modifier.fillMaxSize().background(color)) {
        val mark = Modifier.size(16.dp).background(Color.White)
        when (label) {
            "archive" -> Box(mark.offset(4.dp, 4.dp))
            "other" -> Box(Modifier.offset(140.dp, 70.dp).then(mark))
            else -> Box(mark.offset(4.dp, 70.dp))
        }
    }
}
