from pathlib import Path
import unittest

import capture

HERE = Path(__file__).resolve().parent


class FakeStateFlags:
    ACTIVE = 1 << 0
    PRELIGHT = 1 << 1
    SELECTED = 1 << 2
    INSENSITIVE = 1 << 3
    INCONSISTENT = 1 << 4
    FOCUSED = 1 << 5
    BACKDROP = 1 << 6
    DIR_LTR = 1 << 7
    DIR_RTL = 1 << 8
    LINK = 1 << 9
    VISITED = 1 << 10
    CHECKED = 1 << 11
    DROP_ACTIVE = 1 << 12
    FOCUS_VISIBLE = 1 << 13
    FOCUS_WITHIN = 1 << 14


class FakeRect:
    def __init__(self, x, y, w, h):
        self.x = x
        self.y = y
        self.width = w
        self.height = h

    def get_x(self):
        return self.x

    def get_y(self):
        return self.y

    def get_width(self):
        return self.width

    def get_height(self):
        return self.height


class FakeLayout:
    def __init__(self, text):
        self._text = text

    def get_pixel_extents(self):
        w = len(self._text) * 8
        return FakeRect(0, 2, w, 14), FakeRect(0, 0, w, 19)


class FakeGType:
    def __init__(self, name):
        self.name = name


class FakeOrientation:
    value_nick = "vertical"


class FakeStringObject:
    __gtype__ = FakeGType("GtkStringObject")

    def __init__(self, raw):
        self._raw = raw

    def get_string(self):
        return self._raw


class FakeDataItem:
    __gtype__ = FakeGType("DuiListItem")

    def __init__(self, key, label, instance_id):
        self.item_key = key
        self.item_label = label
        self.instance_id = instance_id


class FakeStringList:
    __gtype__ = FakeGType("GtkStringList")

    def __init__(self, strings):
        self._items = [FakeStringObject(s) for s in strings]

    def get_n_items(self):
        return len(self._items)

    def get_item(self, idx):
        return self._items[idx]


class FakeListStore:
    __gtype__ = FakeGType("GListStore")

    def __init__(self, items):
        self._items = list(items)

    def get_n_items(self):
        return len(self._items)

    def get_item(self, idx):
        return self._items[idx]

    def splice(self, pos, removed, additions):
        self._items[pos : pos + removed] = list(additions)


class FakeNoSelection:
    __gtype__ = FakeGType("GtkNoSelection")

    def __init__(self, inner):
        self._inner = inner

    def get_model(self):
        return self._inner

    def get_n_items(self):
        return self._inner.get_n_items()

    def get_item(self, idx):
        return self._inner.get_item(idx)


class FakeFactory:
    __gtype__ = FakeGType("GtkSignalListItemFactory")


class FakeLabel:
    __gtype__ = FakeGType("GtkLabel")

    def __init__(self, name):
        self._name = name
        self._text = ""
        self._bounds = FakeRect(30, 18, 252, 40)

    def get_name(self):
        return self._name

    def get_text(self):
        return self._text

    def set_text(self, text):
        self._text = text

    def get_css_name(self):
        return "label"

    def get_layout(self):
        return FakeLayout(self._text)

    def get_layout_offsets(self):
        return (0, 10)

    def compute_bounds(self, _window):
        return True, self._bounds


class FakeListItem:
    def __init__(self):
        self._child = None
        self._item = None
        self._position = 0
        self.selectable = True
        self.activatable = True
        self.focusable = True

    def set_selectable(self, v):
        self.selectable = bool(v)

    def set_activatable(self, v):
        self.activatable = bool(v)

    def set_focusable(self, v):
        self.focusable = bool(v)

    def set_child(self, child):
        self._child = child

    def get_child(self):
        return self._child

    def get_item(self):
        return self._item

    def get_position(self):
        return self._position


class FakeRowWidget:
    __gtype__ = FakeGType("GtkListItemWidget")

    def __init__(self, list_item, y):
        self._list_item = list_item
        self._bounds = FakeRect(18, y, 276, 40)
        self._next = None
        if list_item.get_child() is not None:
            list_item.get_child()._bounds = FakeRect(30, y, 252, 40)

    def get_css_name(self):
        return "row"

    def get_visible(self):
        return True

    def get_mapped(self):
        return True

    def get_state_flags(self):
        return FakeStateFlags.DIR_LTR

    def get_first_child(self):
        return self._list_item.get_child()

    def get_next_sibling(self):
        return self._next

    def compute_bounds(self, _window):
        return True, self._bounds


class FakeListView:
    __gtype__ = FakeGType("GtkListView")

    def __init__(self, model=None, factory=None):
        self._model = model
        self._factory = factory
        self._rows = []

    def set_model(self, model):
        self._model = model

    def get_model(self):
        return self._model

    def get_factory(self):
        return self._factory

    def set_rows(self, rows):
        self._rows = list(rows)
        for i, row in enumerate(self._rows):
            row._next = self._rows[i + 1] if i + 1 < len(self._rows) else None

    def get_first_child(self):
        return self._rows[0] if self._rows else None

    def get_css_name(self):
        return "listview"

    def get_css_classes(self):
        return ["view"]

    def get_state_flags(self):
        return FakeStateFlags.DIR_LTR

    def get_orientation(self):
        return FakeOrientation()

    def get_show_separators(self):
        return False

    def get_single_click_activate(self):
        return False

    def get_enable_rubberband(self):
        return False

    def get_focusable(self):
        return False

    def get_can_focus(self):
        return False

    def has_focus(self):
        return False

    def is_focus(self):
        return False


class FakeListBox(FakeListView):
    __gtype__ = FakeGType("GtkListBox")


class FakeWindow:
    def get_focus(self):
        return None

    def is_active(self):
        return True


def _wire_fake_rows(list_view, handlers, model):
    list_items = []
    rows = []
    for i in range(model.get_n_items()):
        li = FakeListItem()
        handlers["setup"](None, li)
        li._item = model.get_item(i)
        li._position = i
        handlers["bind"](None, li)
        list_items.append(li)
        rows.append(FakeRowWidget(li, 18 + i * 40))
    list_view.set_rows(rows)
    return list_items


class CaptureHelperTests(unittest.TestCase):
    def test_authored_and_source_ui_align_with_data_derived_keys(self):
        authored = capture.load_authored()
        objects = capture.parse_source_ui()
        self.assertEqual(objects["list-primary"]["class"], "GtkListView")
        self.assertEqual(objects["source-records"]["class"], "GtkStringList")
        self.assertEqual(objects["source-selection"]["class"], "GtkNoSelection")
        self.assertEqual(objects["source-factory"]["class"], "GtkSignalListItemFactory")
        parsed = [capture.parse_source_record(raw) for raw in objects["source-records"]["items"]]
        self.assertEqual([k for k, _ in parsed], authored["primary"]["keys"])
        self.assertEqual([t for _, t in parsed], authored["primary"]["items"])
        css = capture.build_css(authored)
        self.assertIn("listview, listview.view {", css)
        self.assertIn("listview > row {", css)
        self.assertIn("listview > row > label {", css)
        self.assertIn("listview > row:selected", css)

    def test_extract_derives_keys_from_actual_model_data_not_row_position(self):
        # Deliberately feed non-sequential, shuffled keys in model data to verify
        # keys are read strictly from live model items, never synthesized from row index.
        raw_records = ["zeta-99|Oak", "alpha-07|North", "omega-53|Export Archive 2026"]
        model = FakeNoSelection(FakeStringList(raw_records))
        tracker, handlers, _snap = capture.create_factory_tracker(FakeLabel)
        lv = FakeListView(model=model, factory=FakeFactory())
        _wire_fake_rows(lv, handlers, model)

        out = capture.extract_from_list_view(
            lv,
            FakeListView,
            (FakeListBox,),
            FakeStateFlags,
            tracker,
            window=FakeWindow(),
        )
        self.assertEqual(out["operation"], "Gtk.ListView")
        self.assertEqual(
            out["values"],
            {
                "items": ["Oak", "North", "Export Archive 2026"],
                "keys": ["zeta-99", "alpha-07", "omega-53"],
            },
        )
        self.assertEqual(out["listViewState"]["innerModelGType"], "GtkStringList")
        self.assertTrue(all(r["keySource"] == "model-string-record" for r in out["listViewState"]["rows"]))

        with self.assertRaises(TypeError):
            capture.extract_from_list_view(
                FakeListBox(model=model, factory=FakeFactory()),
                FakeListView,
                (FakeListBox,),
                FakeStateFlags,
                tracker,
            )

    def test_realize_validates_plan_and_populates_model(self):
        authored = capture.load_authored()
        plan = {
            "operation": "list-rows",
            "fields": {
                "items": list(authored["primary"]["items"]),
                "keys": list(authored["primary"]["keys"]),
            },
        }
        lv = FakeListView(factory=FakeFactory())

        def fake_create_model(items, keys):
            objs = [FakeDataItem(k, t, f"model-item-{i + 1}") for i, (t, k) in enumerate(zip(items, keys))]
            store = FakeListStore(objs)
            return FakeNoSelection(store), store, objs

        applied = capture.realize_into_list_view(lv, plan, FakeListView, (FakeListBox,), fake_create_model)
        self.assertEqual(applied["appliedFields"], plan["fields"])
        self.assertEqual(lv.get_model().get_n_items(), 4)

        with self.assertRaises(ValueError):
            capture.realize_into_list_view(
                lv,
                {"operation": "list-rows", "fields": {"items": ["A", "B"], "keys": ["k1", "k1"]}},
                FakeListView,
                (FakeListBox,),
                fake_create_model,
            )
        with self.assertRaises(ValueError):
            capture.realize_into_list_view(
                lv,
                {"operation": "list-boxes", "fields": plan["fields"]},
                FakeListView,
                (FakeListBox,),
                fake_create_model,
            )

    def test_summarize_live_reorder_distinguishes_recycled_row_widgets_from_logical_keys(self):
        authored = capture.load_authored()
        objs = [
            FakeDataItem(k, t, f"model-item-{i + 1}")
            for i, (t, k) in enumerate(zip(authored["primary"]["items"], authored["primary"]["keys"]))
        ]
        store = FakeListStore(objs)
        model = FakeNoSelection(store)
        tracker, handlers, snapshot_factory = capture.create_factory_tracker(FakeLabel)
        lv = FakeListView(model=model, factory=FakeFactory())
        list_items = _wire_fake_rows(lv, handlers, model)

        before_ex = capture.extract_from_list_view(
            lv, FakeListView, (FakeListBox,), FakeStateFlags, tracker, window=FakeWindow()
        )
        before_fac = snapshot_factory()

        # Simulate GTK recycling row-widget-2 and row-widget-3 across swapped keys on splice(1, 2, [obj2, obj1]).
        obj1, obj2 = store.get_item(1), store.get_item(2)
        store.splice(1, 2, [obj2, obj1])
        handlers["unbind"](None, list_items[1])
        handlers["unbind"](None, list_items[2])
        list_items[1]._item = store.get_item(1)
        list_items[1]._position = 1
        handlers["bind"](None, list_items[1])
        list_items[2]._item = store.get_item(2)
        list_items[2]._position = 2
        handlers["bind"](None, list_items[2])
        lv.set_rows([FakeRowWidget(li, 18 + i * 40) for i, li in enumerate(list_items)])

        after_ex = capture.extract_from_list_view(
            lv, FakeListView, (FakeListBox,), FakeStateFlags, tracker, window=FakeWindow()
        )
        after_fac = snapshot_factory()

        summary = capture.summarize_live_reorder(before_ex, after_ex, before_fac, after_fac, (1, 2))
        self.assertTrue(summary["movedItemsPreservedKeyPair"])
        self.assertTrue(summary["movedModelObjectsPreservedIdentity"])
        self.assertTrue(summary["fixedModelObjectsPreservedIdentity"])
        self.assertTrue(summary["fixedRowWidgetsPreserved"])
        self.assertEqual(
            summary["factoryDelta"],
            {"setup": 0, "bind": 2, "unbind": 2, "teardown": 0, "positionChanged": 0},
        )
        self.assertEqual(summary["rowReuse"]["classification"], "recycled-row-widgets-across-keys")
        self.assertEqual(len(summary["rowReuse"]["reboundAcrossKeys"]), 2)
        self.assertEqual(summary["before"]["keys"], ["rec-71", "rec-42", "rec-88", "rec-19"])
        self.assertEqual(summary["after"]["keys"], ["rec-71", "rec-88", "rec-42", "rec-19"])
        # Same physical widgets (row-widget-2, row-widget-3) stayed at slots 1 & 2 while logical keys swapped!
        self.assertEqual(summary["before"]["rowWidgetIds"], summary["after"]["rowWidgetIds"])
        self.assertNotEqual(summary["before"]["modelObjectIds"], summary["after"]["modelObjectIds"])


if __name__ == "__main__":
    unittest.main()
