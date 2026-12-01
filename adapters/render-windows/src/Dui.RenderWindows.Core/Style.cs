using System.Text.Json;

namespace Dui.RenderWindows.Core;

public sealed record Length(double Value, string Unit);

public abstract record StyleValue
{
    public abstract string Kind { get; }
}

public sealed record LengthValue(Length Length) : StyleValue
{
    public override string Kind => "length";
}

public sealed record ClampValue(Length Min, Length Preferred, Length Max) : StyleValue
{
    public override string Kind => "clamp";
}

public sealed record ColorValue(string Value) : StyleValue
{
    public override string Kind => "color";
}

public sealed record NumberValue(double Value) : StyleValue
{
    public override string Kind => "number";
}

public sealed record KeywordValue(string Value) : StyleValue
{
    public override string Kind => "keyword";
}

public sealed record TracksValue(IReadOnlyList<GridTrack> Tracks) : StyleValue
{
    public override string Kind => "tracks";
}

public sealed record TransformsValue(IReadOnlyList<TransformOperation> Operations) : StyleValue
{
    public override string Kind => "transforms";
}

public sealed record TokenValue(string Token, StyleValue? Resolved) : StyleValue
{
    public override string Kind => "token";
}

public sealed record UnresolvedValue(string Text, string Reason, StyleValue? Refinement) : StyleValue
{
    public override string Kind => "unresolved";
}

public abstract record GridTrack
{
    public abstract string Kind { get; }
}

public sealed record LengthGridTrack(Length Length) : GridTrack
{
    public override string Kind => "length";
}

public sealed record FractionGridTrack(double Fraction) : GridTrack
{
    public override string Kind => "fr";
}

public sealed record KeywordGridTrack(string Keyword) : GridTrack
{
    public override string Kind => Keyword;
}

public sealed record MinMaxGridTrack(GridTrack Min, GridTrack Max) : GridTrack
{
    public override string Kind => "minmax";
}

public abstract record TransformOperation
{
    public abstract string Kind { get; }
}

public sealed record TranslateTransform(Length X, Length Y) : TransformOperation
{
    public override string Kind => "translate";
}

public sealed record ScaleTransform(double X, double Y) : TransformOperation
{
    public override string Kind => "scale";
}

public sealed record RotateTransform(double Degrees) : TransformOperation
{
    public override string Kind => "rotate";
}

public sealed record Condition(
    Length? MinWidth,
    Length? MaxWidth,
    string? Interaction,
    string? ColorScheme,
    JsonElement? Expression,
    JsonElement? EqualsValue);

public sealed record StyleSource(string Syntax, string Text);

public sealed record StyleDeclaration(string Property, StyleValue Value, Condition? When, StyleSource From);

public static class StyleJson
{
    public static Length ParseLength(JsonElement element)
    {
        double value = element.RequiredNumber("value");
        string unit = element.RequiredString("unit");
        return new Length(value, unit);
    }

    public static StyleValue ParseStyleValue(JsonElement element)
    {
        string kind = element.RequiredString("kind");
        return kind switch
        {
            "length" => new LengthValue(ParseLength(element)),
            "clamp" => new ClampValue(
                ParseLength(element.GetProperty("min")),
                ParseLength(element.GetProperty("preferred")),
                ParseLength(element.GetProperty("max"))),
            "color" => new ColorValue(element.RequiredString("value")),
            "number" => new NumberValue(element.RequiredNumber("value")),
            "keyword" => new KeywordValue(element.RequiredString("value")),
            "tracks" => new TracksValue(element.GetProperty("tracks").EnumerateArray().Select(ParseGridTrack).ToArray()),
            "transforms" => new TransformsValue(
                element.GetProperty("operations").EnumerateArray().Select(ParseTransformOperation).ToArray()),
            "token" => new TokenValue(
                element.RequiredString("token"),
                element.TryGet("resolved", out JsonElement resolved) ? ParseStyleValue(resolved) : null),
            "unresolved" => new UnresolvedValue(
                element.RequiredString("text"),
                element.RequiredString("reason"),
                element.TryGet("refinement", out JsonElement refinement) ? ParseStyleValue(refinement) : null),
            _ => throw new FormatException($"unknown style value kind '{kind}'"),
        };
    }

    public static GridTrack ParseGridTrack(JsonElement element)
    {
        if (element.ValueKind == JsonValueKind.String)
        {
            return new KeywordGridTrack(element.GetString() ?? "");
        }

        if (element.TryGet("fr", out _))
        {
            return new FractionGridTrack(element.RequiredNumber("fr"));
        }

        if (element.TryGet("min", out JsonElement min) && element.TryGet("max", out JsonElement max))
        {
            return new MinMaxGridTrack(ParseGridTrack(min), ParseGridTrack(max));
        }

        if (element.TryGet("value", out _) && element.TryGet("unit", out _))
        {
            return new LengthGridTrack(ParseLength(element));
        }

        throw new FormatException($"unknown grid track shape: {element.GetRawText()}");
    }

    public static TransformOperation ParseTransformOperation(JsonElement element)
    {
        if (element.TryGet("translate", out JsonElement translate))
        {
            return new TranslateTransform(ParseLength(translate.GetProperty("x")), ParseLength(translate.GetProperty("y")));
        }

        if (element.TryGet("scale", out JsonElement scale))
        {
            return new ScaleTransform(scale.RequiredNumber("x"), scale.RequiredNumber("y"));
        }

        if (element.TryGet("rotate", out JsonElement rotate))
        {
            return new RotateTransform(rotate.RequiredNumber("degrees"));
        }

        throw new FormatException($"unknown transform operation shape: {element.GetRawText()}");
    }

    public static Condition ParseCondition(JsonElement element)
    {
        Length? minWidth = element.TryGet("minWidth", out JsonElement min) ? ParseLength(min) : null;
        Length? maxWidth = element.TryGet("maxWidth", out JsonElement max) ? ParseLength(max) : null;
        string? interaction = element.OptionalString("interaction");
        string? colorScheme = element.OptionalString("colorScheme");
        JsonElement? expression = element.TryGet("expr", out JsonElement expr) ? expr.CloneElement() : null;
        JsonElement? equals = element.TryGet("equals", out JsonElement equalsValue) ? equalsValue.CloneElement() : null;
        return new Condition(minWidth, maxWidth, interaction, colorScheme, expression, equals);
    }

    public static StyleDeclaration ParseDeclaration(JsonElement element)
    {
        JsonElement from = element.GetProperty("from");
        return new StyleDeclaration(
            element.RequiredString("property"),
            ParseStyleValue(element.GetProperty("value")),
            element.TryGet("when", out JsonElement when) ? ParseCondition(when) : null,
            new StyleSource(from.RequiredString("syntax"), from.RequiredString("text")));
    }
}
