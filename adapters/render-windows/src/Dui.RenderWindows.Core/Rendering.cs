using System.Text.Json;

namespace Dui.RenderWindows.Core;

public sealed record RenderEnvironment
{
    public double Width { get; init; } = 390;
    public double Height { get; init; } = 844;
    public double ScaleFactor { get; init; } = 1;
    public double FontScale { get; init; } = 1;
    public string ColorScheme { get; init; } = "light";
    public string? Interaction { get; init; }
    public IExpressionInput ExpressionInput { get; init; } = EmptyExpressionInput.Instance;
}

public readonly record struct LogicalRect(double X, double Y, double Width, double Height)
{
    public static readonly LogicalRect Empty = new(0, 0, 0, 0);
}

public sealed record TextMeasureStyle(
    string FontFamily,
    double FontSize,
    double FontWeight,
    bool Italic,
    double LetterSpacing,
    double LineHeight,
    double LineSpacing,
    string WhiteSpace,
    string TextTransform);

public sealed record MeasuredText(double Width, double Height, double LineHeight);

public interface ITextMeasurer
{
    MeasuredText Measure(string text, TextMeasureStyle style, double maxWidth);
}

public sealed class EstimatedTextMeasurer : ITextMeasurer
{
    public static readonly EstimatedTextMeasurer Instance = new();

    public MeasuredText Measure(string text, TextMeasureStyle style, double maxWidth)
    {
        string[] lines = text.Replace("\r\n", "\n", StringComparison.Ordinal).Split('\n');
        double lineAdvance = Math.Max(style.LineHeight + style.LineSpacing, 1);
        double widest = 0;
        int lineCount = 0;
        foreach (string hardLine in lines)
        {
            double width = hardLine.Length * style.FontSize * 0.54
                + Math.Max(0, hardLine.Length - 1) * style.LetterSpacing;
            if (width <= maxWidth || maxWidth <= 0 || style.WhiteSpace is "pre" or "nowrap")
            {
                widest = Math.Max(widest, width);
                lineCount += 1;
                continue;
            }

            int wrapped = Math.Max(1, (int)Math.Ceiling(width / maxWidth));
            widest = Math.Max(widest, Math.Min(width, maxWidth));
            lineCount += wrapped;
        }

        return new MeasuredText(widest, lineAdvance * Math.Max(1, lineCount), lineAdvance);
    }
}

public sealed class PlannedNode
{
    public required string Id { get; init; }
    public required string Kind { get; init; }
    public string? Tag { get; init; }
    public string? Role { get; init; }
    public LogicalRect Frame { get; set; }
    public LogicalRect ContentFrame { get; set; }
    public EffectiveStyle Style { get; init; } = EffectiveStyle.Empty;
    public string? Text { get; init; }
    public bool Placeholder { get; init; }
    public string? PlaceholderReason { get; init; }
    public IReadOnlyDictionary<string, JsonElement> Props { get; init; } =
        new Dictionary<string, JsonElement>();
    public bool Hidden { get; init; }
    public List<PlannedNode> Children { get; } = [];
}

public sealed record PlannedMotion(
    string Id,
    string Target,
    string Property,
    StyleValue From,
    StyleValue To,
    double DurationMs,
    double DelayMs,
    string EasingKind,
    IReadOnlyList<double>? CubicBezierPoints,
    double? Iterations,
    string TriggerKind);

public sealed class RenderPlan
{
    public required RenderEnvironment Environment { get; init; }
    public required PlannedNode Root { get; init; }
    public required IReadOnlyList<PlannedMotion> Motion { get; init; }
    public required IReadOnlyList<string> Diagnostics { get; init; }
}
