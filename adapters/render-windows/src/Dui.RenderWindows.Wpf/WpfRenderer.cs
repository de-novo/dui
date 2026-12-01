using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Media;
using System.Windows.Shapes;
using Dui.RenderWindows.Core;

namespace Dui.RenderWindows.Wpf;

public static class WpfRenderer
{
    public static FrameworkElement Render(RenderPlan plan)
    {
        Grid root = new()
        {
            Width = plan.Environment.Width,
            Height = plan.Environment.Height,
            Background = Brushes.White,
        };
        FrameworkElement visual = CreateNode(plan.Root, plan);
        root.Children.Add(visual);
        return root;
    }

    private static FrameworkElement CreateNode(PlannedNode node, RenderPlan plan)
    {
        DuiPaintBox host = new()
        {
            DuiStyle = node.Style,
            Environment = plan.Environment,
            Placeholder = node.Placeholder,
            Opacity = node.Style.Number("opacity") ?? 1,
            FlowDirection = node.Style.Keyword("writingDirection") == "rtl" ? FlowDirection.RightToLeft : FlowDirection.LeftToRight,
            ClipToBounds = node.Style.Keyword("overflowX") is "hidden" or "clip"
                || node.Style.Keyword("overflowY") is "hidden" or "clip",
        };
        ApplyNativeElementLayout(host, node, plan);
        Transform? transform = WpfValues.Transform(node.Style, plan.Environment, node.Frame.Width, node.Frame.Height);
        if (transform is not null)
        {
            host.RenderTransform = transform;
            host.RenderTransformOrigin = WpfValues.TransformOrigin(node.Style, plan.Environment);
        }

        Grid content = new();
        host.Child = content;
        FrameworkElement? roleVisual = CreateRoleVisual(node, plan);
        if (roleVisual is not null)
        {
            content.Children.Add(roleVisual);
        }

        if (node.Children.Count > 0)
        {
            Panel childPanel = CreateNativePanel(node, plan);
            childPanel.Margin = new Thickness(node.ContentFrame.X, node.ContentFrame.Y, 0, 0);
            foreach ((PlannedNode child, int index) in node.Children.Select((child, index) => (child, index)))
            {
                FrameworkElement childVisual = CreateNode(child, plan);
                PlaceChild(childPanel, childVisual, child, index);
                childPanel.Children.Add(childVisual);
            }

            content.Children.Add(childPanel);
        }

        return host;
    }


    private static Panel CreateNativePanel(PlannedNode node, RenderPlan plan)
    {
        string? display = node.Style.Keyword("display");
        string? direction = node.Style.Keyword("direction");
        bool absolute = node.Children.Any(child => child.Style.Keyword("position") is "absolute" or "fixed");
        if (absolute)
        {
            return new Canvas();
        }

        if (display is "grid" or "inline-grid" || node.Style.FinalValue("gridTemplateColumns") is not null)
        {
            Grid grid = new();
            foreach (double width in NativeTrackSizes(node, plan, true))
            {
                grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(width) });
            }

            foreach (double height in NativeTrackSizes(node, plan, false))
            {
                grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(height) });
            }

            return grid;
        }

        if (direction == "overlay")
        {
            return new Grid();
        }

        bool row = direction == "row" || display is "flex" or "inline-flex" or "inline" or "inline-block";
        if (node.Style.Keyword("wrap") == "wrap")
        {
            return new WrapPanel { Orientation = row ? Orientation.Horizontal : Orientation.Vertical };
        }

        return new StackPanel { Orientation = row ? Orientation.Horizontal : Orientation.Vertical };
    }

    private static IEnumerable<double> NativeTrackSizes(PlannedNode node, RenderPlan plan, bool columns)
    {
        if (node.Style.FinalValue(columns ? "gridTemplateColumns" : "gridTemplateRows") is not TracksValue tracks)
        {
            yield return 100;
            yield break;
        }

        foreach (GridTrack track in tracks.Tracks)
        {
            yield return track switch
            {
                LengthGridTrack length => LengthResolver.Resolve(length.Length, WpfValues.Context(node.Style, plan.Environment, 100)),
                FractionGridTrack => 100,
                MinMaxGridTrack minMax when minMax.Min is LengthGridTrack minimum => LengthResolver.Resolve(minimum.Length, WpfValues.Context(node.Style, plan.Environment, 100)),
                _ => 100,
            };
        }
    }

    private static void PlaceChild(Panel panel, FrameworkElement visual, PlannedNode child, int index)
    {
        if (panel is Canvas)
        {
            double left = PositionLength(child, "left") ?? 0;
            double top = PositionLength(child, "top") ?? 0;
            Canvas.SetLeft(visual, left);
            Canvas.SetTop(visual, top);
        }
        else if (panel is Grid grid)
        {
            int column = Math.Max(0, (GridInteger(child, "gridColumnStart") ?? 1) - 1);
            int row = Math.Max(0, (GridInteger(child, "gridRowStart") ?? 1) - 1);
            Grid.SetColumn(visual, Math.Min(column, Math.Max(0, grid.ColumnDefinitions.Count - 1)));
            Grid.SetRow(visual, Math.Min(row, Math.Max(0, grid.RowDefinitions.Count - 1)));
            Grid.SetColumnSpan(visual, Math.Max(1, GridInteger(child, "gridColumnSpan") ?? 1));
            Grid.SetRowSpan(visual, Math.Max(1, GridInteger(child, "gridRowSpan") ?? 1));
        }

        Panel.SetZIndex(visual, (int)(child.Style.Number("zIndex") ?? 0) * 1000 + index);
    }

    private static void ApplyNativeElementLayout(FrameworkElement element, PlannedNode node, RenderPlan plan)
    {
        SetDimension(element, node, plan, "width", "minWidth", "maxWidth", true);
        SetDimension(element, node, plan, "height", "minHeight", "maxHeight", false);
        element.Margin = MarginFor(node, plan);
    }

    private static void SetDimension(FrameworkElement element, PlannedNode node, RenderPlan plan, string size, string min, string max, bool width)
    {
        double basis = width ? plan.Environment.Width : plan.Environment.Height;
        if (node.Style.FinalValue(size) is StyleValue value)
        {
            if (width) element.Width = StyleResolver.ResolveLength(value, plan.Environment, node.Style, basis);
            else element.Height = StyleResolver.ResolveLength(value, plan.Environment, node.Style, basis);
        }

        if (node.Style.FinalValue(min) is StyleValue minimum)
        {
            if (width) element.MinWidth = StyleResolver.ResolveLength(minimum, plan.Environment, node.Style, basis);
            else element.MinHeight = StyleResolver.ResolveLength(minimum, plan.Environment, node.Style, basis);
        }

        if (node.Style.FinalValue(max) is StyleValue maximum)
        {
            if (width) element.MaxWidth = StyleResolver.ResolveLength(maximum, plan.Environment, node.Style, basis);
            else element.MaxHeight = StyleResolver.ResolveLength(maximum, plan.Environment, node.Style, basis);
        }
    }

    private static Thickness MarginFor(PlannedNode node, RenderPlan plan)
    {
        bool rtl = node.Style.Keyword("writingDirection") == "rtl";
        double start = LengthValue(node, plan, "marginStart");
        double end = LengthValue(node, plan, "marginEnd");
        return new Thickness(rtl ? end : start, LengthValue(node, plan, "marginTop"), rtl ? start : end, LengthValue(node, plan, "marginBottom"));
    }

    private static double LengthValue(PlannedNode node, RenderPlan plan, string property)
    {
        StyleValue? value = node.Style.FinalValue(property);
        return value is null ? 0 : StyleResolver.ResolveLength(value, plan.Environment, node.Style, plan.Environment.Width);
    }

    private static double? PositionLength(PlannedNode node, string property)
    {
        StyleValue? value = node.Style.FinalValue(property);
        return value is null ? null : LengthResolver.Resolve(value, new LengthContext(0, 0, 1, 16, 16, 0));
    }

    private static int? GridInteger(PlannedNode node, string property) =>
        node.Style.Number(property) is double value ? (int)value : null;

    private static FrameworkElement? CreateRoleVisual(PlannedNode node, RenderPlan plan)
    {
        if (node.Text is not null || node.Role == "text" || node.Placeholder)
        {
            TextBlock text = TextBlockFor(node, plan);
            return text;
        }

        return node.Role switch
        {
            "button" => new Button { Content = node.Text ?? "button", HorizontalContentAlignment = HorizontalAlignment.Center },
            "textField" => new TextBox { Text = PropertyText(node, "value") ?? "", IsReadOnly = true },
            "image" => new System.Windows.Shapes.Rectangle
            {
                Fill = new SolidColorBrush(System.Windows.Media.Color.FromArgb(32, 80, 80, 80)),
                Stroke = Brushes.Gray,
                Stretch = Stretch.Fill,
            },
            "scroll" => new ScrollViewer { HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, VerticalScrollBarVisibility = ScrollBarVisibility.Auto },
            "list" => new ItemsControl(),
            "listItem" => new ListBoxItem { Content = node.Text ?? "list item" },
            "link" => TextBlockFor(node, plan, link: true),
            _ => null,
        };
    }

    private static TextBlock TextBlockFor(PlannedNode node, RenderPlan plan, bool link = false)
    {
        TextMeasureStyle style = StyleResolver.TextStyle(node.Style, plan.Environment);
        string text = node.Text ?? PropertyText(node, "alt") ?? node.Role ?? "placeholder";
        TextBlock block = new()
        {
            Text = text,
            Foreground = WpfValues.Brush(node.Style, "color") ?? Brushes.Black,
            FontFamily = WpfValues.FontFamily(style.FontFamily),
            FontSize = style.FontSize,
            FontWeight = WpfValues.FontWeight(style.FontWeight),
            FontStyle = style.Italic ? FontStyles.Italic : FontStyles.Normal,
            TextWrapping = style.WhiteSpace is "pre" or "nowrap" ? TextWrapping.NoWrap : TextWrapping.Wrap,
            LineHeight = Math.Max(1, style.LineHeight),
            TextTrimming = TextTrimming.None,
        };
        block.TextAlignment = node.Style.Keyword("textAlign") switch
        {
            "center" => TextAlignment.Center,
            "end" => node.Style.Keyword("writingDirection") == "rtl" ? TextAlignment.Left : TextAlignment.Right,
            "right" => TextAlignment.Right,
            "justify" => TextAlignment.Justify,
            _ => node.Style.Keyword("writingDirection") == "rtl" ? TextAlignment.Right : TextAlignment.Left,
        };
        if (node.Style.Keyword("textDecorationLine") is "underline" or "overline" or "line-through" || link)
        {
            block.TextDecorations = node.Style.Keyword("textDecorationLine") == "line-through"
                ? TextDecorations.Strikethrough
                : node.Style.Keyword("textDecorationLine") == "overline"
                    ? TextDecorations.OverLine
                    : TextDecorations.Underline;
        }

        return block;
    }

    private static string? PropertyText(PlannedNode node, string name)
    {
        if (!node.Props.TryGetValue(name, out System.Text.Json.JsonElement value))
        {
            return null;
        }

        EvaluationResult result = ExpressionEvaluator.Evaluate(value, EmptyExpressionInput.Instance);
        return result.Known ? ExpressionEvaluator.AsDisplayText(result.Value) : null;
    }
}
