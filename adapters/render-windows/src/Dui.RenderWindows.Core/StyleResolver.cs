using System.Text.Json;

namespace Dui.RenderWindows.Core;

public sealed record EffectiveValue(StyleValue Value, bool Placeholder, string? PlaceholderReason)
{
    public static EffectiveValue Final(StyleValue value) => new(value, false, null);
}

public sealed class EffectiveStyle
{
    private readonly Dictionary<string, EffectiveValue> values;

    public static readonly EffectiveStyle Empty = new(new Dictionary<string, EffectiveValue>());

    internal EffectiveStyle(Dictionary<string, EffectiveValue> values)
    {
        this.values = values;
    }

    public bool TryGet(string property, out EffectiveValue value) => values.TryGetValue(property, out value!);

    public StyleValue? FinalValue(string property) =>
        values.TryGetValue(property, out EffectiveValue? value) && !value.Placeholder ? value.Value : null;

    public string? Keyword(string property) => FinalValue(property) is KeywordValue keyword ? keyword.Value : null;

    public double? Number(string property) => FinalValue(property) is NumberValue number ? number.Value : null;

    public ColorValue? Color(string property) => FinalValue(property) as ColorValue;

    public IReadOnlyDictionary<string, EffectiveValue> Values => values;
}

public readonly record struct LengthContext(
    double ViewportWidth,
    double ViewportHeight,
    double FontScale,
    double CurrentFontSize,
    double RootFontSize,
    double PercentBasis);

public static class LengthResolver
{
    public static double Resolve(Length length, LengthContext context)
    {
        double logical = length.Unit switch
        {
            "px" or "pt" or "dp" => length.Value,
            "rem" => length.Value * context.RootFontSize,
            "em" => length.Value * context.CurrentFontSize,
            "percent" => length.Value * context.PercentBasis / 100,
            "vw" or "svw" or "lvw" or "dvw" => length.Value * context.ViewportWidth / 100,
            "vh" or "svh" or "lvh" or "dvh" => length.Value * context.ViewportHeight / 100,
            "vmin" => length.Value * Math.Min(context.ViewportWidth, context.ViewportHeight) / 100,
            "vmax" => length.Value * Math.Max(context.ViewportWidth, context.ViewportHeight) / 100,
            "sp" => length.Value * context.FontScale,
            _ => length.Value,
        };
        return logical;
    }

    public static double Resolve(StyleValue value, LengthContext context) =>
        value switch
        {
            LengthValue length => Resolve(length.Length, context),
            ClampValue clamp => Math.Clamp(
                Resolve(clamp.Preferred, context),
                Resolve(clamp.Min, context),
                Resolve(clamp.Max, context)),
            _ => 0,
        };
}

public static class StyleResolver
{
    private static readonly HashSet<string> InheritedProperties =
    [
        "color",
        "fontFamily",
        "fontSize",
        "fontWeight",
        "fontStyle",
        "lineHeight",
        "letterSpacing",
        "textAlign",
        "textTransform",
        "whiteSpace",
        "verticalAlign",
        "fontOpticalSize",
        "lineSpacing",
        "writingDirection",
    ];

    public static EffectiveStyle Resolve(DuiNode node, EffectiveStyle? parent, RenderEnvironment environment)
    {
        Dictionary<string, EffectiveValue> values = [];
        if (parent is not null)
        {
            foreach ((string property, EffectiveValue value) in parent.Values)
            {
                if (InheritedProperties.Contains(property) && !value.Placeholder)
                {
                    values[property] = value;
                }
            }
        }

        foreach (StyleDeclaration declaration in node.Style)
        {
            if (!ConditionHolds(declaration.When, environment))
            {
                continue;
            }

            EffectiveValue? resolved = ResolveValue(declaration.Value, property: declaration.Property, parent);
            if (resolved is not null)
            {
                values[declaration.Property] = resolved;
            }
            else
            {
                values.Remove(declaration.Property);
            }
        }

        return new EffectiveStyle(values);
    }

    public static bool ConditionHolds(Condition? condition, RenderEnvironment environment)
    {
        if (condition is null)
        {
            return true;
        }

        LengthContext widthContext = new(
            environment.Width,
            environment.Height,
            environment.FontScale,
            16,
            16,
            environment.Width);
        if (condition.MinWidth is not null
            && environment.Width < LengthResolver.Resolve(condition.MinWidth, widthContext))
        {
            return false;
        }

        if (condition.MaxWidth is not null
            && environment.Width > LengthResolver.Resolve(condition.MaxWidth, widthContext))
        {
            return false;
        }

        if (condition.Interaction is not null && condition.Interaction != environment.Interaction)
        {
            return false;
        }

        if (condition.ColorScheme is not null && condition.ColorScheme != environment.ColorScheme)
        {
            return false;
        }

        if (condition.Expression is JsonElement expression)
        {
            EvaluationResult result = ExpressionEvaluator.Evaluate(
                expression,
                environment.ExpressionInput,
                environment.Width);
            if (!result.Known)
            {
                return false;
            }

            if (condition.EqualsValue is JsonElement equals)
            {
                object? expected = ExpressionEvaluator.ToClr(equals);
                return ExpressionEvaluator.StrictEquals(result.Value, expected);
            }

            return ExpressionEvaluator.IsTruthy(result.Value);
        }

        return true;
    }

    public static LengthContext LengthContextFor(
        RenderEnvironment environment,
        EffectiveStyle style,
        double percentBasis)
    {
        double fontSize = 16;
        StyleValue? fontSizeValue = style.FinalValue("fontSize");
        if (fontSizeValue is not null)
        {
            fontSize = LengthResolver.Resolve(
                fontSizeValue,
                new LengthContext(
                    environment.Width,
                    environment.Height,
                    environment.FontScale,
                    16,
                    16,
                    percentBasis));
        }

        return new LengthContext(
            environment.Width,
            environment.Height,
            environment.FontScale,
            fontSize,
            16,
            percentBasis);
    }

    public static double ResolveLength(
        StyleValue? value,
        RenderEnvironment environment,
        EffectiveStyle style,
        double percentBasis)
    {
        if (value is null)
        {
            return 0;
        }

        return LengthResolver.Resolve(value, LengthContextFor(environment, style, percentBasis));
    }

    public static TextMeasureStyle TextStyle(EffectiveStyle style, RenderEnvironment environment)
    {
        string fontFamily = style.Keyword("fontFamily") ?? "Segoe UI";
        double fontSize = ResolveOptionalLength(style.FinalValue("fontSize"), environment, style, 16);
        if (fontSize <= 0)
        {
            fontSize = 16;
        }

        double lineHeight;
        StyleValue? lineHeightValue = style.FinalValue("lineHeight");
        if (lineHeightValue is NumberValue multiplier)
        {
            lineHeight = multiplier.Value * fontSize;
        }
        else if (lineHeightValue is not null)
        {
            lineHeight = ResolveOptionalLength(lineHeightValue, environment, style, fontSize);
        }
        else
        {
            lineHeight = fontSize * 1.2;
        }

        double letterSpacing = ResolveOptionalLength(style.FinalValue("letterSpacing"), environment, style, fontSize);
        double lineSpacing = ResolveOptionalLength(style.FinalValue("lineSpacing"), environment, style, fontSize);
        return new TextMeasureStyle(
            fontFamily,
            fontSize,
            style.Number("fontWeight") ?? 400,
            style.Keyword("fontStyle") == "italic",
            letterSpacing,
            lineHeight,
            lineSpacing,
            style.Keyword("whiteSpace") ?? "normal",
            style.Keyword("textTransform") ?? "none");
    }

    public static double ResolveOptionalLength(
        StyleValue? value,
        RenderEnvironment environment,
        EffectiveStyle style,
        double percentBasis) =>
        value is null ? 0 : ResolveLength(value, environment, style, percentBasis);

    private static EffectiveValue? ResolveValue(StyleValue value, string property, EffectiveStyle? parent)
    {
        switch (value)
        {
            case KeywordValue keyword when keyword.Value == "inherit":
                if (parent is not null && parent.TryGet(property, out EffectiveValue inherited))
                {
                    return inherited;
                }

                return null;
            case TokenValue token:
                return token.Resolved is null
                    ? new EffectiveValue(value, true, $"unresolved token '{token.Token}'")
                    : EffectiveValue.Final(token.Resolved);
            case UnresolvedValue unresolved:
                return new EffectiveValue(value, true, unresolved.Reason);
            default:
                return EffectiveValue.Final(value);
        }
    }
}
