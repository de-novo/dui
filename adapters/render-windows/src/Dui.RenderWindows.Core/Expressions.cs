using System.Globalization;
using System.Text.Json;

namespace Dui.RenderWindows.Core;

public interface IExpressionInput
{
    bool TryReadSlot(string slot, out object? value);
    bool TryReadContext(string context, out object? value);
}

public sealed class EmptyExpressionInput : IExpressionInput
{
    public static readonly EmptyExpressionInput Instance = new();

    public bool TryReadSlot(string slot, out object? value)
    {
        value = null;
        return false;
    }

    public bool TryReadContext(string context, out object? value)
    {
        value = null;
        return false;
    }
}

public readonly record struct EvaluationResult(bool Known, object? Value)
{
    public static readonly EvaluationResult Unknown = new(false, null);
}

public sealed class UndefinedValue
{
    public static readonly UndefinedValue Instance = new();

    private UndefinedValue()
    {
    }
}

public static class ExpressionEvaluator
{
    public static EvaluationResult Evaluate(JsonElement expression, IExpressionInput input, double viewportWidth = 0)
    {
        if (!expression.TryGet("kind", out JsonElement kindElement) || kindElement.ValueKind != JsonValueKind.String)
        {
            return EvaluationResult.Unknown;
        }

        string kind = kindElement.GetString() ?? "";
        switch (kind)
        {
            case "literal":
                return new EvaluationResult(true, ToClr(expression.GetProperty("value")));
            case "undefined":
                return new EvaluationResult(true, UndefinedValue.Instance);
            case "slot":
                if (input.TryReadSlot(expression.RequiredString("slot"), out object? slotValue))
                {
                    return new EvaluationResult(true, slotValue);
                }

                return EvaluationResult.Unknown;
            case "context":
                if (input.TryReadContext(expression.RequiredString("context"), out object? contextValue))
                {
                    return new EvaluationResult(true, contextValue);
                }

                return EvaluationResult.Unknown;
            case "object":
            case "record":
            {
                JsonElement fields = expression.TryGet("properties", out JsonElement properties)
                    ? properties
                    : expression.GetProperty("fields");
                Dictionary<string, object?> result = [];
                foreach (JsonProperty field in fields.EnumerateObject())
                {
                    EvaluationResult value = Evaluate(field.Value, input, viewportWidth);
                    if (!value.Known)
                    {
                        return EvaluationResult.Unknown;
                    }

                    result[field.Name] = value.Value;
                }

                return new EvaluationResult(true, result);
            }
            case "array":
            {
                List<object?> result = [];
                foreach (JsonElement item in expression.GetProperty("items").EnumerateArray())
                {
                    EvaluationResult value = Evaluate(item, input, viewportWidth);
                    if (!value.Known)
                    {
                        return EvaluationResult.Unknown;
                    }

                    result.Add(value.Value);
                }

                return new EvaluationResult(true, result);
            }
            case "index":
            case "optionalIndex":
            {
                EvaluationResult target = Evaluate(expression.GetProperty("object"), input, viewportWidth);
                EvaluationResult key = Evaluate(expression.GetProperty("key"), input, viewportWidth);
                if (!target.Known || !key.Known)
                {
                    return EvaluationResult.Unknown;
                }

                return Index(target.Value, key.Value, kind == "optionalIndex");
            }
            case "conditional":
            {
                EvaluationResult condition = Evaluate(expression.GetProperty("condition"), input, viewportWidth);
                if (!condition.Known)
                {
                    return EvaluationResult.Unknown;
                }

                return Evaluate(
                    expression.GetProperty(IsTruthy(condition.Value) ? "consequent" : "alternate"),
                    input,
                    viewportWidth);
            }
            case "unary":
            {
                EvaluationResult value = Evaluate(expression.GetProperty("value"), input, viewportWidth);
                return value.Known && expression.RequiredString("operator") == "!"
                    ? new EvaluationResult(true, !IsTruthy(value.Value))
                    : EvaluationResult.Unknown;
            }
            case "binary":
                return EvaluateBinary(expression, input, viewportWidth);
            case "viewportMatches":
            {
                bool matches = true;
                if (expression.TryGet("minWidth", out JsonElement minWidth))
                {
                    matches = matches && viewportWidth >= minWidth.GetProperty("value").GetDouble();
                }

                if (expression.TryGet("maxWidth", out JsonElement maxWidth))
                {
                    matches = matches && viewportWidth <= maxWidth.GetProperty("value").GetDouble();
                }

                return new EvaluationResult(true, matches);
            }
            default:
                return EvaluationResult.Unknown;
        }
    }

    public static bool IsTruthy(object? value) =>
        value switch
        {
            null => false,
            UndefinedValue => false,
            bool boolean => boolean,
            double number => number != 0 && !double.IsNaN(number),
            string text => text.Length > 0,
            _ => true,
        };

    public static string AsDisplayText(object? value) =>
        value switch
        {
            null => "null",
            UndefinedValue => "undefined",
            bool boolean => boolean ? "true" : "false",
            double number => number.ToString("0.###", CultureInfo.InvariantCulture),
            string text => text,
            IReadOnlyDictionary<string, object?> => "[object]",
            IReadOnlyList<object?> items => string.Join(",", items.Select(AsDisplayText)),
            _ => Convert.ToString(value, CultureInfo.InvariantCulture) ?? "",
        };

    private static EvaluationResult EvaluateBinary(JsonElement expression, IExpressionInput input, double viewportWidth)
    {
        string operation = expression.RequiredString("operator");
        EvaluationResult left = Evaluate(expression.GetProperty("left"), input, viewportWidth);
        if (operation == "&&")
        {
            if (!left.Known)
            {
                return EvaluationResult.Unknown;
            }

            return !IsTruthy(left.Value)
                ? left
                : Evaluate(expression.GetProperty("right"), input, viewportWidth);
        }

        if (operation == "||")
        {
            if (!left.Known)
            {
                return EvaluationResult.Unknown;
            }

            return IsTruthy(left.Value)
                ? left
                : Evaluate(expression.GetProperty("right"), input, viewportWidth);
        }

        if (operation == "??")
        {
            if (!left.Known)
            {
                return EvaluationResult.Unknown;
            }

            return left.Value is null or UndefinedValue
                ? Evaluate(expression.GetProperty("right"), input, viewportWidth)
                : left;
        }

        EvaluationResult right = Evaluate(expression.GetProperty("right"), input, viewportWidth);
        if (!left.Known || !right.Known)
        {
            return EvaluationResult.Unknown;
        }

        object? result = operation switch
        {
            "+" => Add(left.Value, right.Value),
            "===" => StrictEquals(left.Value, right.Value),
            "!==" => !StrictEquals(left.Value, right.Value),
            ">" => Compare(left.Value, right.Value) is double greaterThan && greaterThan > 0,
            ">=" => Compare(left.Value, right.Value) is double greaterOrEqual && greaterOrEqual >= 0,
            "<" => Compare(left.Value, right.Value) is double lessThan && lessThan < 0,
            "<=" => Compare(left.Value, right.Value) is double lessOrEqual && lessOrEqual <= 0,
            "in" => left.Value is string key
                && right.Value is IReadOnlyDictionary<string, object?> objectValue
                && objectValue.ContainsKey(key),
            _ => null,
        };
        return operation is "+" or "===" or "!==" or ">" or ">=" or "<" or "<=" or "in"
            ? new EvaluationResult(true, result)
            : EvaluationResult.Unknown;
    }

    private static object Add(object? left, object? right)
    {
        if (left is double leftNumber && right is double rightNumber)
        {
            return leftNumber + rightNumber;
        }

        return AsDisplayText(left) + AsDisplayText(right);
    }

    private static double? Compare(object? left, object? right)
    {
        if (left is double leftNumber && right is double rightNumber)
        {
            return leftNumber.CompareTo(rightNumber);
        }

        if (left is string leftText && right is string rightText)
        {
            return string.CompareOrdinal(leftText, rightText);
        }

        return null;
    }

    internal static bool StrictEquals(object? left, object? right)
    {
        if (left is null || right is null)
        {
            return left is null && right is null;
        }

        if (left is UndefinedValue || right is UndefinedValue)
        {
            return left is UndefinedValue && right is UndefinedValue;
        }

        if (left is bool leftBool && right is bool rightBool)
        {
            return leftBool == rightBool;
        }

        if (left is double leftNumber && right is double rightNumber)
        {
            return leftNumber.Equals(rightNumber);
        }

        if (left is string leftText && right is string rightText)
        {
            return leftText == rightText;
        }

        return ReferenceEquals(left, right);
    }

    private static EvaluationResult Index(object? target, object? key, bool optional)
    {
        if (target is null or UndefinedValue)
        {
            return optional ? new EvaluationResult(true, UndefinedValue.Instance) : EvaluationResult.Unknown;
        }

        if (target is IReadOnlyDictionary<string, object?> objectValue && key is string textKey)
        {
            return objectValue.TryGetValue(textKey, out object? value)
                ? new EvaluationResult(true, value)
                : new EvaluationResult(true, UndefinedValue.Instance);
        }

        if (target is IReadOnlyList<object?> items && key is double index && index >= 0 && index < items.Count)
        {
            return new EvaluationResult(true, items[(int)index]);
        }

        return EvaluationResult.Unknown;
    }

    internal static object? ToClr(JsonElement value) =>
        value.ValueKind switch
        {
            JsonValueKind.Null => null,
            JsonValueKind.True => true,
            JsonValueKind.False => false,
            JsonValueKind.Number => value.GetDouble(),
            JsonValueKind.String => value.GetString(),
            JsonValueKind.Array => value.EnumerateArray().Select(ToClr).ToArray(),
            JsonValueKind.Object => value.EnumerateObject().ToDictionary(
                property => property.Name,
                property => ToClr(property.Value)),
            _ => null,
        };
}
