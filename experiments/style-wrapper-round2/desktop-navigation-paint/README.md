# Desktop navigation and paint order

This source audit covers WinUI with Windows App SDK 2.7.0, WPF on .NET 11, and GTK 4.24.1. The native runs below are proposed. Source collection used two already-running Boat research VMs. The audit collected no desktop pixels.

| Target | Read and draw | What the neutral rule can lose |
|---|---|---|
| WinUI navigation | Read the page type and optional parameter from Frame.Navigate. The frame exposes BackStack and ForwardStack entries. | Disabling navigation-stack recording removes the transition from those stacks. Preserve that policy separately from the destination. [Navigate](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.navigate?view=windows-app-sdk-2.0) · [Stack policy](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.isnavigationstackenabled?view=windows-app-sdk-2.0) |
| WinUI paint | The immediate Canvas orders each child by Canvas.ZIndex, with later children above earlier ones at equal depth. | An unset depth is −1 on this toolkit. The order is local to the Canvas. [Canvas.ZIndex](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.canvas.zindex?view=windows-app-sdk-2.0) |
| WPF navigation | NavigationService records back and forward journal entries. A Navigate call can carry data to navigation event listeners. | Persisting that event data as a route argument would invent a journal field. Saving custom journal state requires an explicit operation. [Journal](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/app-development/navigation-overview) · [ExtraData](https://learn.microsoft.com/en-us/dotnet/api/system.windows.navigation.navigationeventargs.extradata?view=windowsdesktop-11.0) |
| WPF paint | Panel.ZIndex orders sibling visuals. Higher values appear in front and ties retain child order. | The default value is 0. This operation alone cannot express a CSS stacking context. [Panel.ZIndex](https://learn.microsoft.com/en-us/dotnet/api/system.windows.controls.panel.zindex?view=windowsdesktop-11.0) · [Pinned WPF source](https://github.com/dotnet/wpf/blob/ae7ab9b222d2af2bfb33cef2ee008252b49b5a2f/src/Microsoft.DotNet.Wpf/src/PresentationFramework/System/Windows/Controls/Panel.cs) |
| GTK navigation | A GtkStack selects one named page. GtkLinkButton activates a URI through the launcher. | Neither operation provides the requested route-argument object and back stack. Preserve the unsupported-target diagnostic. [GtkStack](https://docs.gtk.org/gtk4/class.Stack.html) · [GtkLinkButton](https://docs.gtk.org/gtk4/class.LinkButton.html) |
| GTK paint | GtkOverlay presents overlays over its primary child. Overlay sibling order determines their relative paint order. | Clipping and measurement flags affect other parts of layout. There is no CSS z-index scalar on GtkOverlay. [GtkOverlay](https://docs.gtk.org/gtk4/class.Overlay.html) |

## Measurement plans

This pass did not run these plans. A later host records the oracle below and keeps the screenshot, if it takes one, separate from this note. Viewports match the staged plans: logical content 390 by 844 and 1440 by 920.

WinUI, Windows App SDK 2.7.0, API view `windows-app-sdk-2.0`. After `Arrange`, at 96 dpi and at 150 percent.

- Navigation oracle: `BackStack` count, the last `PageStackEntry.SourcePageType`, `PageStackEntry.Parameter`, and the visible content type. Run the `Navigate(typeof(DetailPage), 7)` expression with `IsNavigationStackEnabled` left at its default, then again after setting it false. Pixels are not the destination oracle.
- Paint oracle: sample the overlap of the two rectangles after `Arrange`. The remarks' expectation is the `ZIndex` 1 fill over the unset sibling, and the later declaration when both values are 1. Repeat the same attached values as children of a Grid and record which parent interpreted them. Write the sample color only from that host.

WPF, .NET 11, tree `ae7ab9b222d2af2bfb33cef2ee008252b49b5a2f`. After `UpdateLayout`, device-independent pixels at 96 dpi and at 150 percent. Use a standalone `Frame` or `NavigationWindow`.

- Navigation oracle: `CanGoBack`, `JournalEntry.Name`, `JournalEntry.Source`, and `NavigationEventArgs.ExtraData` from the Navigate handler. Record `ExtraData` as event data. Record `CustomContentState` only for an `AddBackEntry` call. An XBAP hosted in Internet Explorer is a separate host: the overview says that host shows the journal in the browser navigation UI.
- Paint oracle: sample the overlap after `UpdateLayout`. The remarks' expectation is value 5 in front of value 1. For equal values, the source says `Panel.Children` order, and the ascending key `(z << 32) + index` keeps the lower index first. The host sample is the record of which index is visible. Do not score a stacking context. The remarks page does not define one.

GTK 4.24.1, commit `2ea935e3ec680fb122f245b28e18c3495df8c344`. After size allocation, scale 1 and scale 2.

- Navigation oracle: `gtk_stack_get_visible_child_name` and the `GtkStackPage` name. Confirm the installed `gtk/gtkstack.h` has the function list above and no back-stack symbol. For the two link buttons, record which launcher type `gtk_link_button_activate_link` constructs. A launched URI is not a stack child.
- Paint oracle: sample the overlap of `navy` and `orange` after allocation. The source expectation is the main child snapshotted first and each later `add_overlay` sibling snapshotted later. Record `gtk_overlay_set_clip_overlay` and `gtk_overlay_set_measure_overlay` as flags that leave sibling order unchanged. Write the sample color only from that host.

## Citation index

WinUI pages were fetched with `?view=windows-app-sdk-2.0`. WPF API pages resolved to `?view=windowsdesktop-11.0`. SHA-256 is of the HTML body when this pass stored one.

| Page | Status and size | SHA-256 |
| --- | --- | --- |
| [Frame](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame?view=windows-app-sdk-2.0) | 200, 247,317 | `746d387701a24638fcf5572365c7ce08b13bcc6f990a45fc34b947380c1c6475` |
| [Frame.Navigate](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.navigate?view=windows-app-sdk-2.0) | 200, 75,530 | `ca042e2e3351599326fb398617149f0976f7567e28b739bc73720148e0d2c0e1` |
| [Frame.BackStack](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.backstack?view=windows-app-sdk-2.0) | 200, 51,643 | `79330d0095f42988866cec512e8ac79c5bea8b3b0b71aece27fb18da2d0ed6d5` |
| [Frame.GoBack](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.goback?view=windows-app-sdk-2.0) | 200, 59,304 | `f980e54f1fd0930538826f7ae1b87833ad6d70116c853e1d159ebc2c1a61e7a9` |
| [NavigationEventArgs.Parameter](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.navigation.navigationeventargs.parameter?view=windows-app-sdk-2.0) | 200, 51,150 | `195e2e79a0cb9791e536efe5d7fc77297bc501f6c10769788b41d7eb364de4d0` |
| [Canvas.ZIndex](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.canvas.zindex?view=windows-app-sdk-2.0) | 200, 51,614 | `a733e8809942504747c87f2a4f3541b40dc677ba4ee14360370e8f0456659fa5` |
| [PageStackEntry](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.navigation.pagestackentry?view=windows-app-sdk-2.0) | 200, 63,475 | body hash not retained |
| [NavigateToType](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.navigatetotype?view=windows-app-sdk-2.0) | 200, 55,884 | body hash not retained |
| [IsNavigationStackEnabled](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.frame.isnavigationstackenabled?view=windows-app-sdk-2.0) | 200, 51,844 | body hash not retained |
| [Release channels](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/release-channels) | 200, 63,108 | `60dce3f66d93c6e0c41b27a529311fc0e586a3c93d97e294cbd4977f7065a051` |
| [WPF navigation overview](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/app-development/navigation-overview) | 200, 170,514 | `16a6b796c3379dd2c3d543a1d5de17c629777df1591c8a57b1731064313f238f` |
| [NavigationService.Navigate](https://learn.microsoft.com/en-us/dotnet/api/system.windows.navigation.navigationservice.navigate?view=windowsdesktop-11.0) | 200, 96,240 | `3eaa05124d9957e3dfb62a4d037b573f64f6146029908fafcf3c83a8c7eea96b` |
| [ExtraData](https://learn.microsoft.com/en-us/dotnet/api/system.windows.navigation.navigationeventargs.extradata?view=windowsdesktop-11.0) | 200, 55,556 | `0771aaff83bd206c0764cd3d2cc01b348873884f1533c3ffd274b038fb18c50e` |
| [JournalEntry](https://learn.microsoft.com/en-us/dotnet/api/system.windows.navigation.journalentry?view=windowsdesktop-11.0) | 200, 89,317 | `7e6f446550fc38daca8b895bca90484d38b31a78c37fb431e114a519b85a9103` |
| [Panel.ZIndex](https://learn.microsoft.com/en-us/dotnet/api/system.windows.controls.panel.zindex?view=windowsdesktop-11.0) | 200, 61,154 | `e5650668645bb49945f87f54a1e7540848ae8b862c95d9b35ff222b9230c045b` |
| [GTK index](https://docs.gtk.org/gtk4/) | 200, 290,942 | `d80cc917e714dfa6d65aff7415dd29e005069fa63fff7daa443960ac89be88ad` |
| [Gtk.Stack](https://docs.gtk.org/gtk4/class.Stack.html) | 200, 57,374 | `694cf97c0e18e0b0f487c7fb4dfb77c48c94fc5ed5f867c009a1410a0a21d792` |
| [Gtk.Overlay](https://docs.gtk.org/gtk4/class.Overlay.html) | 200, 45,490 | `9fc0becbb3a8bcfab2c784d3bef2d804efbc8ea33bb14a2750e360750ed8dccb` |
| [Gtk.LinkButton](https://docs.gtk.org/gtk4/class.LinkButton.html) | 200, 57,096 | `7b51d0098072d3c1ded37c3724fd64cefa00bfa73ccf85212ec0090e65dc9666` |

Source trees: GTK tag `4.24.1` commit `2ea935e3ec680fb122f245b28e18c3495df8c344`; WPF tag `v11.0.0` commit `ae7ab9b222d2af2bfb33cef2ee008252b49b5a2f`. `Panel.cs` at that commit is 38,713 bytes and 1,056 lines. `gtkoverlay.c` is 17,921 bytes. `gtklinkbutton.c` is 22,653 bytes. `gtkstack.h` is 9,093 bytes.
