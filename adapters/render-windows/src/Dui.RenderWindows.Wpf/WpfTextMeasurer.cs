using System.Globalization;
using System.Windows;
using System.Windows.Media;
using Dui.RenderWindows.Core;

namespace Dui.RenderWindows.Wpf;

public sealed class WpfTextMeasurer : ITextMeasurer
{
    private readonly double pixelsPerDip;

    public WpfTextMeasurer(double pixelsPerDip = 1)
    {
        this.pixelsPerDip = pixelsPerDip;
    }

    public MeasuredText Measure(string text, TextMeasureStyle style, double maxWidth)
    {
        Typeface typeface = new(
            WpfValues.FontFamily(style.FontFamily),
            style.Italic ? FontStyles.Italic : FontStyles.Normal,
            WpfValues.FontWeight(style.FontWeight),
            FontStretches.Normal);
        FormattedText formatted = new(
            text,
            CultureInfo.InvariantCulture,
            FlowDirection.LeftToRight,
            typeface,
            style.FontSize,
            Brushes.Black,
            pixelsPerDip)
        {
            MaxTextWidth = style.WhiteSpace is "pre" or "nowrap" || maxWidth <= 0
                ? double.PositiveInfinity
                : maxWidth,
            LineHeight = Math.Max(1, style.LineHeight),
        };
        double lineAdvance = Math.Max(1, style.LineHeight + style.LineSpacing);
        double lines = Math.Max(1, Math.Ceiling(formatted.Height / Math.Max(1, style.LineHeight)));
        return new MeasuredText(formatted.WidthIncludingTrailingWhitespace, lineAdvance * lines, lineAdvance);
    }
}
