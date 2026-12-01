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
        Canvas root = new()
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
            Width = Math.Max(0, node.Frame.Width),
            Height = Math.Max(0, node.Frame.Height),
            DuiStyle = node.Style,
            Environment = plan.Environment,
            Placeholder = node.Placeholder,
            Opacity = node.Style.Number("opacity") ?? 1,
            FlowDirection = node.Style.Keyword("writingDirection") == "rtl" ? FlowDirection.RightToLeft : FlowDirection.LeftToRight,
            ClipToBounds = node.Style.Keyword("overflowX") is "hidden" or "clip"
                || node.Style.Keyword("overflowY") is "hidden" or "clip",
        };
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
            Canvas childCanvas = new()
            {
                Width = Math.Max(0, node.ContentFrame.Width),
                Height = Math.Max(0, node.ContentFrame.Height),
                Margin = new Thickness(node.ContentFrame.X, node.ContentFrame.Y, 0, 0),
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Top,
            };
            foreach ((PlannedNode child, int index) in node.Children.Select((child, index) => (child, index)))
            {
                FrameworkElement childVisual = CreateNode(child, plan);
                Canvas.SetLeft(childVisual, child.Frame.X - node.ContentFrame.X);
                Canvas.SetTop(childVisual, child.Frame.Y - node.ContentFrame.Y);
                Canvas.SetZIndex(childVisual, (int)(node.Children.Count + (child.Style.Number("zIndex") ?? 0) * 1000 + index));
                childCanvas.Children.Add(childVisual);
            }

            content.Children.Add(childCanvas);
        }

        return host;
    }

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
