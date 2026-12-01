using System.Text.Json;

namespace Dui.RenderWindows.Core;

public sealed record DuiScreen(string Id, string Name, string Component);

public sealed record DuiBranchArm(JsonElement When, IReadOnlyList<DuiNode> Children);

public sealed class DuiNode
{
    public required string Kind { get; init; }
    public required string Id { get; init; }
    public string? Tag { get; init; }
    public string? Role { get; init; }
    public string? InstanceComponent { get; init; }
    public string? Reason { get; init; }
    public IReadOnlyList<StyleDeclaration> Style { get; init; } = [];
    public IReadOnlyList<DuiNode> Children { get; init; } = [];
    public IReadOnlyList<JsonElement> TextParts { get; init; } = [];
    public IReadOnlyDictionary<string, JsonElement> Props { get; init; } =
        new Dictionary<string, JsonElement>();
    public JsonElement? BranchOn { get; init; }
    public IReadOnlyList<DuiBranchArm> Arms { get; init; } = [];
    public JsonElement? ListSource { get; init; }
}

public sealed record DuiComponent(string Id, string Name, DuiNode Root);

public sealed record DuiMotion(
    string Id,
    string Target,
    string Property,
    JsonElement Trigger,
    StyleValue From,
    StyleValue To,
    double DurationMs,
    double DelayMs,
    JsonElement Easing,
    double? Iterations,
    StyleValue? ReducedMotionValue);

public sealed class DuiModel
{
    public required IReadOnlyList<DuiScreen> Screens { get; init; }
    public required IReadOnlyList<DuiComponent> Components { get; init; }
    public required IReadOnlyDictionary<string, StyleValue> Tokens { get; init; }
    public required IReadOnlyList<DuiMotion> Motion { get; init; }

    public static DuiModel Parse(string json)
    {
        using JsonDocument document = JsonDocument.Parse(json);
        return Parse(document.RootElement);
    }

    public static DuiModel Parse(JsonElement root)
    {
        if (root.RequiredNumber("schemaVersion") != 1)
        {
            throw new FormatException("only source model schemaVersion 1 is supported");
        }

        List<DuiScreen> screens = [];
        if (root.TryGet("screens", out JsonElement screensElement))
        {
            foreach (JsonElement screen in screensElement.EnumerateArray())
            {
                screens.Add(new DuiScreen(
                    screen.RequiredString("id"),
                    screen.RequiredString("name"),
                    screen.RequiredString("component")));
            }
        }

        List<DuiComponent> components = [];
        if (root.TryGet("components", out JsonElement componentsElement))
        {
            foreach (JsonElement component in componentsElement.EnumerateArray())
            {
                components.Add(new DuiComponent(
                    component.RequiredString("id"),
                    component.RequiredString("name"),
                    ParseNode(component.GetProperty("root"))));
            }
        }

        Dictionary<string, StyleValue> tokens = [];
        if (root.TryGet("tokens", out JsonElement tokensElement))
        {
            foreach (JsonElement token in tokensElement.EnumerateArray())
            {
                tokens[token.RequiredString("id")] = StyleJson.ParseStyleValue(token.GetProperty("value"));
            }
        }

        List<DuiMotion> motion = [];
        if (root.TryGet("motion", out JsonElement motionElement))
        {
            foreach (JsonElement item in motionElement.EnumerateArray())
            {
                StyleValue? reducedMotionValue = null;
                if (item.TryGet("reducedMotion", out JsonElement reduced)
                    && reduced.TryGet("value", out JsonElement reducedValue))
                {
                    reducedMotionValue = StyleJson.ParseStyleValue(reducedValue);
                }

                motion.Add(new DuiMotion(
                    item.RequiredString("id"),
                    item.RequiredString("target"),
                    item.RequiredString("property"),
                    item.GetProperty("trigger").CloneElement(),
                    StyleJson.ParseStyleValue(item.GetProperty("from")),
                    StyleJson.ParseStyleValue(item.GetProperty("to")),
                    item.RequiredNumber("durationMs"),
                    item.TryGet("delayMs", out JsonElement delay) ? delay.GetDouble() : 0,
                    item.GetProperty("easing").CloneElement(),
                    item.TryGet("iterations", out JsonElement iterations) ? iterations.GetDouble() : null,
                    reducedMotionValue));
            }
        }

        return new DuiModel
        {
            Screens = screens,
            Components = components,
            Tokens = tokens,
            Motion = motion,
        };
    }

    public DuiComponent SelectComponent(string? screenOrComponentId = null)
    {
        if (Components.Count == 0)
        {
            throw new FormatException("the source model has no components");
        }

        if (screenOrComponentId is null)
        {
            string? componentId = Screens.Count == 0 ? null : Screens[0].Component;
            return Components.FirstOrDefault(component => component.Id == componentId) ?? Components[0];
        }

        DuiComponent? direct = Components.FirstOrDefault(component => component.Id == screenOrComponentId);
        if (direct is not null)
        {
            return direct;
        }

        DuiScreen? screen = Screens.FirstOrDefault(candidate => candidate.Id == screenOrComponentId);
        if (screen is not null)
        {
            return Components.First(component => component.Id == screen.Component);
        }

        throw new FormatException($"unknown screen or component '{screenOrComponentId}'");
    }

    private static DuiNode ParseNode(JsonElement element)
    {
        string kind = element.RequiredString("kind");
        List<DuiNode> children = [];
        if (element.TryGet("children", out JsonElement childrenElement))
        {
            foreach (JsonElement child in childrenElement.EnumerateArray())
            {
                children.Add(ParseNode(child));
            }
        }

        List<StyleDeclaration> style = [];
        if (element.TryGet("style", out JsonElement styleElement))
        {
            foreach (JsonElement declaration in styleElement.EnumerateArray())
            {
                style.Add(StyleJson.ParseDeclaration(declaration));
            }
        }

        List<JsonElement> parts = [];
        if (element.TryGet("parts", out JsonElement partsElement))
        {
            foreach (JsonElement part in partsElement.EnumerateArray())
            {
                parts.Add(part.CloneElement());
            }
        }

        Dictionary<string, JsonElement> props = [];
        if (element.TryGet("props", out JsonElement propsElement) && propsElement.ValueKind == JsonValueKind.Object)
        {
            foreach (JsonProperty property in propsElement.EnumerateObject())
            {
                props[property.Name] = property.Value.CloneElement();
            }
        }

        List<DuiBranchArm> arms = [];
        if (element.TryGet("arms", out JsonElement armsElement))
        {
            foreach (JsonElement arm in armsElement.EnumerateArray())
            {
                List<DuiNode> armChildren = [];
                if (arm.TryGet("children", out JsonElement armChildrenElement))
                {
                    foreach (JsonElement child in armChildrenElement.EnumerateArray())
                    {
                        armChildren.Add(ParseNode(child));
                    }
                }

                arms.Add(new DuiBranchArm(arm.GetProperty("when").CloneElement(), armChildren));
            }
        }

        return new DuiNode
        {
            Kind = kind,
            Id = element.RequiredString("id"),
            Tag = element.OptionalString("tag"),
            Role = element.OptionalString("role"),
            InstanceComponent = element.OptionalString("component"),
            Reason = element.OptionalString("reason"),
            Style = style,
            Children = children,
            TextParts = parts,
            Props = props,
            BranchOn = element.TryGet("on", out JsonElement on) ? on.CloneElement() : null,
            Arms = arms,
            ListSource = element.TryGet("source", out JsonElement source) ? source.CloneElement() : null,
        };
    }
}
