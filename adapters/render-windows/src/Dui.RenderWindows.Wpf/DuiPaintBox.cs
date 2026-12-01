using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using Dui.RenderWindows.Core;

namespace Dui.RenderWindows.Wpf;

public sealed class DuiPaintBox : Decorator
{
    public EffectiveStyle DuiStyle { get; set; } = EffectiveStyle.Empty;
    public RenderEnvironment Environment { get; set; } = new();
    public bool Placeholder { get; set; }

    protected override void OnRender(DrawingContext drawingContext)
    {
        Rect rect = new(0, 0, ActualWidth, ActualHeight);
        if (rect.Width <= 0 || rect.Height <= 0)
        {
            return;
        }

        Brush? background = WpfValues.Brush(DuiStyle, "background");
        double radius = CornerRadius();
        if (background is not null)
        {
            drawingContext.DrawRoundedRectangle(background, null, rect, radius, radius);
        }

        DrawDots(drawingContext, rect);
        if (Placeholder)
        {
            drawingContext.DrawRectangle(
                null,
                new Pen(new SolidColorBrush(Colors.DarkOrange), 1) { DashStyle = DashStyles.Dash },
                new Rect(0.5, 0.5, Math.Max(0, rect.Width - 1), Math.Max(0, rect.Height - 1)));
        }

        DrawBorders(drawingContext, rect);
        base.OnRender(drawingContext);
    }

    private void DrawDots(DrawingContext drawingContext, Rect rect)
    {
        if (DuiStyle.Color("dotColor") is not ColorValue dotColor)
        {
            return;
        }

        double radius = Length("dotRadius", rect.Width);
        double tileWidth = Math.Max(radius * 2, Length("tileWidth", rect.Width));
        double tileHeight = Math.Max(radius * 2, Length("tileHeight", rect.Height));
        if (radius <= 0 || tileWidth <= 0 || tileHeight <= 0)
        {
            return;
        }

        Brush brush = new SolidColorBrush(WpfValues.Color(dotColor));
        for (double y = tileHeight / 2; y < rect.Height; y += tileHeight)
        {
            for (double x = tileWidth / 2; x < rect.Width; x += tileWidth)
            {
                drawingContext.DrawEllipse(brush, null, new Point(x, y), radius, radius);
            }
        }
    }

    private void DrawBorders(DrawingContext drawingContext, Rect rect)
    {
        DrawEdge(drawingContext, "top", new Point(0, 0), new Point(rect.Width, 0), rect.Width);
        DrawEdge(drawingContext, "right", new Point(rect.Width, 0), new Point(rect.Width, rect.Height), rect.Height);
        DrawEdge(drawingContext, "bottom", new Point(rect.Width, rect.Height), new Point(0, rect.Height), rect.Width);
        DrawEdge(drawingContext, "left", new Point(0, rect.Height), new Point(0, 0), rect.Height);
    }

    private void DrawEdge(DrawingContext drawingContext, string side, Point start, Point end, double basis)
    {
        string capitalized = char.ToUpperInvariant(side[0]) + side[1..];
        double width = Length($"border{capitalized}Width", basis);
        if (width <= 0)
        {
            width = Length("borderWidth", basis);
        }

        string? edgeStyle = DuiStyle.Keyword($"border{capitalized}Style") ?? DuiStyle.Keyword("borderStyle");
        if (width <= 0 || edgeStyle is null or "none" or "hidden")
        {
            return;
        }

        ColorValue? color = DuiStyle.Color($"border{capitalized}Color") ?? DuiStyle.Color("borderColor");
        Brush brush = new SolidColorBrush(color is null ? Colors.Black : WpfValues.Color(color));
        Pen pen = new(brush, width);
        if (edgeStyle is "dashed" or "dotted")
        {
            pen.DashStyle = edgeStyle == "dashed" ? DashStyles.Dash : DashStyles.Dot;
        }

        Point centerStart = start;
        Point centerEnd = end;
        double inset = width / 2;
        if (side == "top")
        {
            centerStart = start with { Y = inset };
            centerEnd = end with { Y = inset };
        }
        else if (side == "right")
        {
            centerStart = start with { X = start.X - inset };
            centerEnd = end with { X = end.X - inset };
        }
        else if (side == "bottom")
        {
            centerStart = start with { Y = start.Y - inset };
            centerEnd = end with { Y = end.Y - inset };
        }
        else
        {
            centerStart = start with { X = inset };
            centerEnd = end with { X = inset };
        }

        drawingContext.DrawLine(pen, centerStart, centerEnd);
    }

    private double CornerRadius()
    {
        double uniform = Length("borderRadius", ActualWidth);
        double maximum = uniform;
        foreach (string property in new[]
        {
            "borderTopLeftRadius",
            "borderTopRightRadius",
            "borderBottomRightRadius",
            "borderBottomLeftRadius",
        })
        {
            maximum = Math.Max(maximum, Length(property, ActualWidth));
        }

        return maximum;
    }

    private double Length(string property, double basis)
    {
        StyleValue? value = DuiStyle.FinalValue(property);
        return value is null ? 0 : StyleResolver.ResolveLength(value, Environment, DuiStyle, basis);
    }
}
