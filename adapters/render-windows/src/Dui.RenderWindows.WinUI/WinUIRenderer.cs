using System.Globalization;
using Dui.RenderWindows.Core;
using Microsoft.UI;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace Dui.RenderWindows.WinUI;

public sealed class WinUITextMeasurer : ITextMeasurer
{
    public MeasuredText Measure(string text, TextMeasureStyle style, double maxWidth)
    {
        TextBlock block = new()
        {
            Text = text,
            FontFamily = WinUIValues.FontFamily(style.FontFamily),
            FontSize = style.FontSize,
            FontWeight = WinUIValues.FontWeight(style.FontWeight),
            FontStyle = style.Italic ? Windows.UI.Text.FontStyle.Italic : Windows.UI.Text.FontStyle.Normal,
            TextWrapping = style.WhiteSpace is "pre" or "nowrap" ? TextWrapping.NoWrap : TextWrapping.Wrap,
            LineHeight = Math.Max(1, style.LineHeight),
        };
        block.Measure(new Size(maxWidth <= 0 ? double.PositiveInfinity : maxWidth, double.PositiveInfinity));
        double lines = Math.Max(1, Math.Ceiling(block.DesiredSize.Height / Math.Max(1, style.LineHeight)));
        double advance = Math.Max(1, style.LineHeight + style.LineSpacing);
        return new MeasuredText(block.DesiredSize.Width, lines * advance, advance);
    }
}

public static class WinUIRenderer
{
    public static FrameworkElement Render(RenderPlan plan)
    {
        Canvas root = new()
        {
            Width = plan.Environment.Width,
            Height = plan.Environment.Height,
            Background = new SolidColorBrush(Colors.White),
        };
        root.Children.Add(CreateNode(plan.Root, plan));
        return root;
    }

    private static FrameworkElement CreateNode(PlannedNode node, RenderPlan plan)
    {
        Grid host = new()
        {
            Width = Math.Max(0, node.Frame.Width),
            Height = Math.Max(0, node.Frame.Height),
            Opacity = node.Style.Number("opacity") ?? 1,
            FlowDirection = node.Style.Keyword("writingDirection") == "rtl" ? FlowDirection.RightToLeft : FlowDirection.LeftToRight,
        };
        Canvas.SetLeft(host, 0);
        Canvas.SetTop(host, 0);
        AddPaint(host, node, plan);
        FrameworkElement? roleVisual = CreateRoleVisual(node, plan);
        if (roleVisual is not null)
        {
            host.Children.Add(roleVisual);
        }

        if (node.Children.Count > 0)
        {
            Canvas children = new()
            {
                Width = Math.Max(0, node.ContentFrame.Width),
                Height = Math.Max(0, node.ContentFrame.Height),
                Margin = new Thickness(node.ContentFrame.X, node.ContentFrame.Y, 0, 0),
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Top,
            };
            foreach ((PlannedNode child, int index) in node.Children.Select((child, index) => (child, index)))
            {
                FrameworkElement visual = CreateNode(child, plan);
                Canvas.SetLeft(visual, child.Frame.X - node.ContentFrame.X);
                Canvas.SetTop(visual, child.Frame.Y - node.ContentFrame.Y);
                Canvas.SetZIndex(visual, (int)(child.Style.Number("zIndex") ?? 0) * 1000 + index);
                children.Children.Add(visual);
            }

            host.Children.Add(children);
        }

        if (node.Style.FinalValue("transform") is TransformsValue transforms)
        {
            CompositeTransform composite = new();
            foreach (TransformOperation operation in transforms.Operations)
            {
                switch (operation)
                {
                    case Dui.RenderWindows.Core.TranslateTransform translate:
                        composite.TranslateX += LengthResolver.Resolve(
                            translate.X,
                            WinUIValues.Context(node.Style, plan.Environment, node.Frame.Width));
                        composite.TranslateY += LengthResolver.Resolve(
                            translate.Y,
                            WinUIValues.Context(node.Style, plan.Environment, node.Frame.Height));
                        break;
                    case Dui.RenderWindows.Core.ScaleTransform scale:
                        composite.ScaleX *= scale.X;
                        composite.ScaleY *= scale.Y;
                        break;
                    case Dui.RenderWindows.Core.RotateTransform rotate:
                        composite.Rotation += rotate.Degrees;
                        break;
                }
            }

            host.RenderTransform = composite;
        }

        return host;
    }

    private static void AddPaint(Grid host, PlannedNode node, RenderPlan plan)
    {
        CornerRadius radius = new(Length(node, "borderRadius", plan));
        Border paint = new()
        {
            Width = Math.Max(0, node.Frame.Width),
            Height = Math.Max(0, node.Frame.Height),
            CornerRadius = radius,
            Background = WinUIValues.Brush(node.Style, "background"),
        };
        double borderWidth = Length(node, "borderWidth", plan);
        if (borderWidth > 0)
        {
            paint.BorderThickness = new Thickness(borderWidth);
            paint.BorderBrush = WinUIValues.Brush(node.Style, "borderColor") ?? new SolidColorBrush(Colors.Black);
        }

        if (node.Placeholder)
        {
            paint.BorderThickness = new Thickness(Math.Max(1, borderWidth));
            paint.BorderBrush = new SolidColorBrush(Colors.DarkOrange);
        }

        host.Children.Add(paint);
        AddDots(host, node, plan);
    }

    private static void AddDots(Grid host, PlannedNode node, RenderPlan plan)
    {
        if (node.Style.Color("dotColor") is not ColorValue dotColor)
        {
            return;
        }

        double radius = Length(node, "dotRadius", plan);
        double tileWidth = Math.Max(radius * 2, Length(node, "tileWidth", plan));
        double tileHeight = Math.Max(radius * 2, Length(node, "tileHeight", plan));
        if (radius <= 0 || tileWidth <= 0 || tileHeight <= 0 || tileWidth > 1024 || tileHeight > 1024)
        {
            return;
        }

        Canvas dots = new() { Width = node.Frame.Width, Height = node.Frame.Height, IsHitTestVisible = false };
        SolidColorBrush brush = new(WinUIValues.Color(dotColor));
        for (double y = tileHeight / 2; y < node.Frame.Height; y += tileHeight)
        {
            for (double x = tileWidth / 2; x < node.Frame.Width; x += tileWidth)
            {
                Ellipse dot = new()
                {
                    Width = radius * 2,
                    Height = radius * 2,
                    Fill = brush,
                };
                Canvas.SetLeft(dot, x - radius);
                Canvas.SetTop(dot, y - radius);
                dots.Children.Add(dot);
            }
        }

        host.Children.Add(dots);
    }

    private static FrameworkElement? CreateRoleVisual(PlannedNode node, RenderPlan plan)
    {
        if (node.Text is not null || node.Role == "text" || node.Placeholder)
        {
            return TextBlockFor(node, plan);
        }

        return node.Role switch
        {
            "button" => new Button { Content = node.Text ?? "button" },
            "textField" => new TextBox { Text = PropertyText(node, "value") ?? "", IsReadOnly = true },
            "image" => new Rectangle
            {
                Fill = new SolidColorBrush(Windows.UI.Color.FromArgb(32, 80, 80, 80)),
                Stroke = new SolidColorBrush(Colors.Gray),
            },
            "scroll" => new ScrollViewer
            {
                HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            },
            "list" => new ItemsControl(),
            "listItem" => new ListViewItem { Content = node.Text ?? "list item" },
            "link" => new HyperlinkButton { Content = node.Text ?? PropertyText(node, "href") ?? "link" },
            _ => null,
        };
    }

    private static TextBlock TextBlockFor(PlannedNode node, RenderPlan plan)
    {
        TextMeasureStyle measure = StyleResolver.TextStyle(node.Style, plan.Environment);
        return new TextBlock
        {
            Text = node.Text ?? PropertyText(node, "alt") ?? node.Role ?? "placeholder",
            Foreground = WinUIValues.Brush(node.Style, "color") ?? new SolidColorBrush(Colors.Black),
            FontFamily = WinUIValues.FontFamily(measure.FontFamily),
            FontSize = measure.FontSize,
            FontWeight = WinUIValues.FontWeight(measure.FontWeight),
            FontStyle = measure.Italic ? Windows.UI.Text.FontStyle.Italic : Windows.UI.Text.FontStyle.Normal,
            TextWrapping = measure.WhiteSpace is "pre" or "nowrap" ? TextWrapping.NoWrap : TextWrapping.Wrap,
            LineHeight = Math.Max(1, measure.LineHeight),
            TextAlignment = node.Style.Keyword("textAlign") switch
            {
                "center" => TextAlignment.Center,
                "end" => node.Style.Keyword("writingDirection") == "rtl" ? TextAlignment.Left : TextAlignment.Right,
                "right" => TextAlignment.Right,
                "justify" => TextAlignment.Justify,
                _ => node.Style.Keyword("writingDirection") == "rtl" ? TextAlignment.Right : TextAlignment.Left,
            },
        };
    }

    private static double Length(PlannedNode node, string property, RenderPlan plan)
    {
        StyleValue? value = node.Style.FinalValue(property);
        return value is null ? 0 : StyleResolver.ResolveLength(value, plan.Environment, node.Style, node.Frame.Width);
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

internal static class WinUIValues
{
    public static Windows.UI.Color Color(ColorValue color)
    {
        string hex = color.Value.TrimStart('#');
        byte red = byte.Parse(hex[..2], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        byte green = byte.Parse(hex[2..4], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        byte blue = byte.Parse(hex[4..6], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        byte alpha = hex.Length == 8
            ? byte.Parse(hex[6..8], NumberStyles.HexNumber, CultureInfo.InvariantCulture)
            : (byte)255;
        return Windows.UI.Color.FromArgb(alpha, red, green, blue);
    }

    public static Brush? Brush(EffectiveStyle style, string property) =>
        style.Color(property) is ColorValue color ? new SolidColorBrush(Color(color)) : null;

    public static FontFamily FontFamily(string familyList)
    {
        string first = familyList.Split(',')[0].Trim().Trim('"', '\'');
        return new FontFamily(first.Length == 0 || first is "sans-serif" or "serif" or "system-ui" ? "Segoe UI" : first);
    }

    public static Windows.UI.Text.FontWeight FontWeight(double weight) =>
        new() { Weight = (ushort)Math.Clamp(Math.Round(weight), 1, 999) };

    public static LengthContext Context(EffectiveStyle style, RenderEnvironment environment, double basis) =>
        StyleResolver.LengthContextFor(environment, style, basis);
}
