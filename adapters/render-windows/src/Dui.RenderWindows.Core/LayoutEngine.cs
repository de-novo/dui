using System.Text.Json;

namespace Dui.RenderWindows.Core;

public sealed class LayoutEngine
{
    private readonly DuiModel model;
    private readonly RenderEnvironment environment;
    private readonly ITextMeasurer measurer;
    private readonly List<string> diagnostics = [];

    private LayoutEngine(DuiModel model, RenderEnvironment environment, ITextMeasurer measurer)
    {
        this.model = model;
        this.environment = environment;
        this.measurer = measurer;
    }

    public static RenderPlan Create(
        DuiModel model,
        RenderEnvironment environment,
        ITextMeasurer? measurer = null,
        string? screenOrComponentId = null)
    {
        LayoutEngine engine = new(model, environment, measurer ?? EstimatedTextMeasurer.Instance);
        DuiComponent component = model.SelectComponent(screenOrComponentId);
        PlannedNode root = engine.LayoutNode(component.Root, null, environment.Width, environment.Height);
        root.Frame = new LogicalRect(0, 0, Math.Min(environment.Width, root.Frame.Width), root.Frame.Height);
        return new RenderPlan
        {
            Environment = environment,
            Root = root,
            Motion = model.Motion.Select(ConvertMotion).ToArray(),
            Diagnostics = engine.diagnostics,
        };
    }

    private static PlannedMotion ConvertMotion(DuiMotion motion)
    {
        string easingKind = motion.Easing.RequiredString("kind");
        IReadOnlyList<double>? points = null;
        if (motion.Easing.TryGet("points", out JsonElement pointsElement))
        {
            points = pointsElement.EnumerateArray().Select(point => point.GetDouble()).ToArray();
        }

        return new PlannedMotion(
            motion.Id,
            motion.Target,
            motion.Property,
            motion.From,
            motion.To,
            motion.DurationMs,
            motion.DelayMs,
            easingKind,
            points,
            motion.Iterations,
            motion.Trigger.RequiredString("kind"));
    }

    private PlannedNode LayoutNode(
        DuiNode node,
        EffectiveStyle? parentStyle,
        double availableWidth,
        double availableHeight)
    {
        foreach (DuiNode expanded in ExpandNode(node))
        {
            if (!ReferenceEquals(expanded, node))
            {
                return LayoutNode(expanded, parentStyle, availableWidth, availableHeight);
            }
        }

        EffectiveStyle style = node.Kind == "text"
            ? parentStyle ?? EffectiveStyle.Empty
            : StyleResolver.Resolve(node, parentStyle, environment);
        string? text = node.Kind == "text" ? EvaluateText(node) : null;
        bool placeholder = node.Kind == "placeholder" || HasUnresolvedPaintValue(style);
        string? placeholderReason = node.Reason ?? FirstUnresolvedReason(style);
        if (placeholder && text is null)
        {
            text = placeholderReason is null ? "unresolved" : $"unresolved: {placeholderReason}";
        }

        PlannedNode planned = new()
        {
            Id = node.Id,
            Kind = node.Kind,
            Tag = node.Tag,
            Role = node.Role ?? (node.Kind == "text" ? "text" : node.Kind == "layer" ? "container" : null),
            Style = style,
            Text = text is null ? null : ApplyTextTransform(text, style.Keyword("textTransform")),
            Placeholder = placeholder,
            PlaceholderReason = placeholderReason,
            Props = node.Props,
            Hidden = style.Keyword("display") == "none",
        };

        if (planned.Hidden)
        {
            planned.Frame = LogicalRect.Empty;
            planned.ContentFrame = LogicalRect.Empty;
            return planned;
        }

        double borderLeft = HorizontalBorderWidth(style, "left", availableWidth);
        double borderRight = HorizontalBorderWidth(style, "right", availableWidth);
        double borderTop = VerticalBorderWidth(style, "top", availableHeight);
        double borderBottom = VerticalBorderWidth(style, "bottom", availableHeight);
        (double paddingLeft, double paddingRight) = HorizontalPadding(style, availableWidth);
        (double paddingTop, double paddingBottom) = VerticalPadding(style, availableHeight);
        (double marginLeft, double marginRight) = HorizontalMargin(style, availableWidth);
        (double marginTop, double marginBottom) = VerticalMargin(style, availableHeight);

        double horizontalExtras = paddingLeft + paddingRight + borderLeft + borderRight;
        double verticalExtras = paddingTop + paddingBottom + borderTop + borderBottom;
        double availableContentWidth = Math.Max(0, availableWidth - horizontalExtras - marginLeft - marginRight);
        double availableContentHeight = Math.Max(0, availableHeight - verticalExtras - marginTop - marginBottom);

        TextMeasureStyle? textStyle = null;
        MeasuredText? measuredText = null;
        if (planned.Text is not null)
        {
            textStyle = StyleResolver.TextStyle(style, environment);
            measuredText = measurer.Measure(planned.Text, textStyle, availableContentWidth);
        }

        double explicitWidth = Dimension(style, "width", availableWidth, environment, style);
        double explicitHeight = Dimension(style, "height", availableHeight, environment, style);
        string? widthKeyword = style.Keyword("width");
        string? heightKeyword = style.Keyword("height");

        double contentWidth;
        if (explicitWidth >= 0)
        {
            contentWidth = style.Keyword("boxSizing") == "content-box" ? explicitWidth : Math.Max(0, explicitWidth - horizontalExtras);
        }
        else if (widthKeyword == "fit" || measuredText is not null || IsInlineLevel(node, style))
        {
            contentWidth = measuredText?.Width ?? 0;
        }
        else
        {
            contentWidth = availableContentWidth;
        }

        contentWidth = ApplyMinMax(
            contentWidth,
            style,
            "minWidth",
            "maxWidth",
            availableWidth,
            horizontalExtras);

        LayoutChildren(planned, node, style, contentWidth, availableContentHeight);

        double childrenWidth = planned.Children.Count == 0 ? 0 : planned.Children.Max(child => child.Frame.X + child.Frame.Width + OuterMarginLeft(child) + OuterMarginRight(child));
        double childrenHeight = planned.Children.Count == 0 ? 0 : planned.Children.Max(child => child.Frame.Y + child.Frame.Height + OuterMarginTop(child) + OuterMarginBottom(child));
        double intrinsicWidth = Math.Max(measuredText?.Width ?? 0, childrenWidth);
        double intrinsicHeight = Math.Max(measuredText?.Height ?? 0, childrenHeight);

        if (explicitWidth < 0 && (widthKeyword is "auto" or "fit" || measuredText is not null || IsInlineLevel(node, style)))
        {
            contentWidth = intrinsicWidth;
        }

        if (explicitWidth >= 0 && style.Keyword("boxSizing") == "content-box")
        {
            contentWidth = explicitWidth;
        }

        double contentHeight;
        if (explicitHeight >= 0)
        {
            contentHeight = style.Keyword("boxSizing") == "content-box" ? explicitHeight : Math.Max(0, explicitHeight - verticalExtras);
        }
        else if (heightKeyword == "fill")
        {
            contentHeight = availableContentHeight;
        }
        else
        {
            contentHeight = intrinsicHeight;
        }

        contentHeight = ApplyMinMax(
            contentHeight,
            style,
            "minHeight",
            "maxHeight",
            availableHeight,
            verticalExtras);
        contentWidth = ApplyMinMax(
            contentWidth,
            style,
            "minWidth",
            "maxWidth",
            availableWidth,
            horizontalExtras);

        planned.Frame = new LogicalRect(
            marginLeft,
            marginTop,
            Math.Max(0, contentWidth + horizontalExtras),
            Math.Max(0, contentHeight + verticalExtras));
        planned.ContentFrame = new LogicalRect(
            borderLeft + paddingLeft,
            borderTop + paddingTop,
            Math.Max(0, contentWidth),
            Math.Max(0, contentHeight));

        ApplyPositionOffsets(planned, style, availableWidth, availableHeight);
        return planned;
    }

    private IEnumerable<DuiNode> ExpandNode(DuiNode node)
    {
        switch (node.Kind)
        {
            case "fragment":
                foreach (DuiNode child in node.Children)
                {
                    yield return child;
                }

                yield break;
            case "branch":
            {
                if (node.BranchOn is not JsonElement on)
                {
                    yield break;
                }

                EvaluationResult value = ExpressionEvaluator.Evaluate(on, environment.ExpressionInput, environment.Width);
                DuiBranchArm? fallback = null;
                DuiBranchArm? selected = null;
                foreach (DuiBranchArm arm in node.Arms)
                {
                    if (arm.When.ValueKind == JsonValueKind.String && arm.When.GetString() == "otherwise")
                    {
                        fallback = arm;
                        continue;
                    }

                    if (!value.Known)
                    {
                        continue;
                    }

                    if (arm.When.TryGet("truthy", out JsonElement truthy)
                        && truthy.GetBoolean() == ExpressionEvaluator.IsTruthy(value.Value))
                    {
                        selected = arm;
                        break;
                    }

                    if (arm.When.TryGet("equals", out JsonElement equals)
                        && ExpressionEvaluator.StrictEquals(value.Value, ExpressionEvaluator.ToClr(equals)))
                    {
                        selected = arm;
                        break;
                    }
                }

                foreach (DuiNode child in (selected ?? fallback)?.Children ?? [])
                {
                    yield return child;
                }

                yield break;
            }
            case "instance":
            {
                DuiComponent? target = model.Components.FirstOrDefault(component => component.Id == node.InstanceComponent);
                if (target is null)
                {
                    yield return PlaceholderNode(node, "unknown component instance");
                }
                else
                {
                    diagnostics.Add($"instance {node.Id} is expanded without prop or outlet substitution");
                    yield return target.Root;
                }

                yield break;
            }
            case "outlet":
            case "renderFunction":
            case "invoke":
            case "createElement":
                diagnostics.Add($"{node.Kind} {node.Id} is drawn as a placeholder");
                yield return PlaceholderNode(node, $"{node.Kind} is not executable model content");
                yield break;
            case "list":
                diagnostics.Add($"list {node.Id} uses its item template once; runtime collection playback is outside static layout");
                foreach (DuiNode child in node.Children.Take(1))
                {
                    yield return child;
                }

                yield break;
            default:
                yield return node;
                yield break;
        }
    }

    private DuiNode PlaceholderNode(DuiNode source, string reason) =>
        new()
        {
            Kind = "placeholder",
            Id = source.Id,
            Reason = reason,
        };

    private void LayoutChildren(
        PlannedNode planned,
        DuiNode node,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight)
    {
        List<DuiNode> children = [];
        foreach (DuiNode child in node.Children)
        {
            children.AddRange(ExpandChildList(child));
        }

        if (children.Count == 0)
        {
            return;
        }

        string display = style.Keyword("display") ?? (node.Tag is "span" or "a" ? "inline" : "block");
        string direction = style.Keyword("direction") ?? "column";
        if (display is "grid" or "inline-grid" || style.FinalValue("gridTemplateColumns") is not null)
        {
            LayoutGrid(planned, children, style, contentWidth, contentHeight);
        }
        else if (direction == "overlay" || display == "contents" && direction == "overlay")
        {
            LayoutOverlay(planned, children, style, contentWidth, contentHeight);
        }
        else if (display is "flex" or "inline-flex" || direction is "row" or "column")
        {
            LayoutFlex(planned, children, style, contentWidth, contentHeight, direction == "row");
        }
        else if (display is "inline" or "inline-block")
        {
            LayoutInline(planned, children, style, contentWidth, contentHeight);
        }
        else if (display is "table" or "table-row" or "table-cell")
        {
            LayoutTable(planned, children, style, contentWidth, contentHeight);
        }
        else
        {
            LayoutBlock(planned, children, style, contentWidth, contentHeight);
        }

        foreach (PlannedNode child in planned.Children)
        {
            child.Frame = new LogicalRect(
                planned.ContentFrame.X + child.Frame.X,
                planned.ContentFrame.Y + child.Frame.Y,
                child.Frame.Width,
                child.Frame.Height);
            child.ContentFrame = new LogicalRect(
                child.ContentFrame.X,
                child.ContentFrame.Y,
                child.ContentFrame.Width,
                child.ContentFrame.Height);
        }
    }

    private IEnumerable<DuiNode> ExpandChildList(DuiNode node)
    {
        if (node.Kind is "fragment" or "branch" or "list")
        {
            foreach (DuiNode expanded in ExpandNode(node))
            {
                yield return expanded;
            }
        }
        else
        {
            yield return node;
        }
    }

    private void LayoutBlock(
        PlannedNode planned,
        IReadOnlyList<DuiNode> children,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight)
    {
        double gap = ResolveGap(style, "rowGap", contentHeight);
        double y = 0;
        foreach (DuiNode child in children)
        {
            PlannedNode laidOut = LayoutNode(child, style, contentWidth, contentHeight);
            if (IsOutOfFlow(laidOut))
            {
                planned.Children.Add(laidOut);
                continue;
            }

            laidOut.Frame = new LogicalRect(laidOut.Frame.X, y + laidOut.Frame.Y, laidOut.Frame.Width, laidOut.Frame.Height);
            y += laidOut.Frame.Y + laidOut.Frame.Height + OuterMarginBottom(laidOut) + gap;
            planned.Children.Add(laidOut);
        }

        LayoutOutOfFlowChildren(planned, style, contentWidth, contentHeight);
    }

    private void LayoutInline(
        PlannedNode planned,
        IReadOnlyList<DuiNode> children,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight)
    {
        double x = 0;
        double y = 0;
        double lineHeight = 0;
        foreach (DuiNode child in children)
        {
            PlannedNode laidOut = LayoutNode(child, style, Math.Max(0, contentWidth - x), contentHeight);
            if (x > 0 && contentWidth > 0 && x + laidOut.Frame.Width > contentWidth)
            {
                x = 0;
                y += lineHeight;
                lineHeight = 0;
            }

            laidOut.Frame = new LogicalRect(x + laidOut.Frame.X, y + laidOut.Frame.Y, laidOut.Frame.Width, laidOut.Frame.Height);
            x += laidOut.Frame.X + laidOut.Frame.Width + ResolveGap(style, "columnGap", contentWidth);
            lineHeight = Math.Max(lineHeight, laidOut.Frame.Height + OuterMarginBottom(laidOut));
            planned.Children.Add(laidOut);
        }

        LayoutOutOfFlowChildren(planned, style, contentWidth, contentHeight);
    }

    private void LayoutOverlay(
        PlannedNode planned,
        IReadOnlyList<DuiNode> children,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight)
    {
        foreach (DuiNode child in children)
        {
            PlannedNode laidOut = LayoutNode(child, style, contentWidth, contentHeight);
            laidOut.Frame = new LogicalRect(laidOut.Frame.X, laidOut.Frame.Y, laidOut.Frame.Width, laidOut.Frame.Height);
            planned.Children.Add(laidOut);
        }
    }

    private void LayoutTable(
        PlannedNode planned,
        IReadOnlyList<DuiNode> children,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight)
    {
        bool rowContainer = children.All(child => child.StyleKeyword("display") is "table-row" or null);
        if (rowContainer)
        {
            LayoutBlock(planned, children, style, contentWidth, contentHeight);
            return;
        }

        int count = Math.Max(1, children.Count);
        double cellWidth = count == 0 ? contentWidth : Math.Max(0, (contentWidth - ResolveGap(style, "columnGap", contentWidth) * (count - 1)) / count);
        double x = 0;
        foreach (DuiNode child in children)
        {
            PlannedNode laidOut = LayoutNode(child, style, cellWidth, contentHeight);
            laidOut.Frame = new LogicalRect(x + laidOut.Frame.X, laidOut.Frame.Y, laidOut.Frame.Width, laidOut.Frame.Height);
            x += cellWidth + ResolveGap(style, "columnGap", contentWidth);
            planned.Children.Add(laidOut);
        }
    }

    private void LayoutFlex(
        PlannedNode planned,
        IReadOnlyList<DuiNode> children,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight,
        bool row)
    {
        IReadOnlyList<DuiNode> visualOrder = children
            .Select((child, index) => (child, index, order: child.Style
                .Select(declaration => declaration.Property == "order" && declaration.Value is NumberValue number ? number.Value : (double?)null)
                .LastOrDefault(value => value is not null)))
            .OrderBy(item => item.order ?? 0)
            .ThenBy(item => item.index)
            .Select(item => item.child)
            .ToArray();
        double mainSize = row ? contentWidth : contentHeight;
        double crossSize = row ? contentHeight : contentWidth;
        double mainGap = ResolveGap(style, row ? "columnGap" : "rowGap", mainSize);
        if (style.FinalValue("gap") is not null)
        {
            mainGap = StyleResolver.ResolveLength(style.FinalValue("gap"), environment, style, mainSize);
        }

        List<PlannedNode> normal = [];
        List<PlannedNode> outOfFlow = [];
        foreach (DuiNode child in visualOrder)
        {
            PlannedNode laidOut = LayoutNode(child, style, row ? contentWidth : contentWidth, row ? contentHeight : contentHeight);
            if (IsOutOfFlow(laidOut))
            {
                outOfFlow.Add(laidOut);
            }
            else if (!laidOut.Hidden)
            {
                normal.Add(laidOut);
            }
        }

        double baseMain = normal.Sum(child => row ? child.Frame.Width : child.Frame.Height)
            + mainGap * Math.Max(0, normal.Count - 1);
        double free = Math.Max(0, mainSize - baseMain);
        double growTotal = normal.Sum(child => child.Style.Number("grow") ?? 0);
        if (growTotal > 0 && free > 0)
        {
            foreach (PlannedNode child in normal)
            {
                double grow = child.Style.Number("grow") ?? 0;
                if (grow <= 0)
                {
                    continue;
                }

                double extra = free * grow / growTotal;
                child.Frame = row
                    ? new LogicalRect(child.Frame.X, child.Frame.Y, child.Frame.Width + extra, child.Frame.Height)
                    : new LogicalRect(child.Frame.X, child.Frame.Y, child.Frame.Width, child.Frame.Height + extra);
            }
        }

        double cursor = 0;
        double maxCross = 0;
        foreach (PlannedNode child in normal)
        {
            double childMain = row ? child.Frame.Width : child.Frame.Height;
            double childCross = row ? child.Frame.Height : child.Frame.Width;
            double x = row ? cursor : 0;
            double y = row ? 0 : cursor;
            child.Frame = new LogicalRect(x + child.Frame.X, y + child.Frame.Y, child.Frame.Width, child.Frame.Height);
            cursor += childMain + mainGap;
            maxCross = Math.Max(maxCross, childCross);
        }

        double usedMain = Math.Max(0, cursor - mainGap);
        double remaining = Math.Max(0, mainSize - usedMain);
        string justify = style.Keyword("justifyContent") ?? "start";
        double startOffset = justify switch
        {
            "center" => remaining / 2,
            "end" => remaining,
            _ => 0,
        };
        double extraGap = justify switch
        {
            "spaceBetween" when normal.Count > 1 => remaining / (normal.Count - 1),
            "spaceAround" when normal.Count > 0 => remaining / normal.Count,
            "spaceEvenly" when normal.Count > 0 => remaining / (normal.Count + 1),
            _ => 0,
        };
        if (justify == "spaceAround" && normal.Count > 0)
        {
            startOffset = extraGap / 2;
        }
        else if (justify == "spaceEvenly")
        {
            startOffset = extraGap;
        }

        cursor = startOffset;
        string align = style.Keyword("alignItems") ?? "stretch";
        foreach (PlannedNode child in normal)
        {
            double childMain = row ? child.Frame.Width : child.Frame.Height;
            double childCross = row ? child.Frame.Height : child.Frame.Width;
            double crossOffset = align switch
            {
                "center" => Math.Max(0, (crossSize - childCross) / 2),
                "end" or "baseline" => Math.Max(0, crossSize - childCross),
                _ => 0,
            };
            if (align == "stretch" && crossSize > childCross)
            {
                child.Frame = row
                    ? new LogicalRect(child.Frame.X, child.Frame.Y, child.Frame.Width, crossSize)
                    : new LogicalRect(child.Frame.X, child.Frame.Y, crossSize, child.Frame.Height);
            }

            double x = row ? cursor : crossOffset;
            double y = row ? crossOffset : cursor;
            child.Frame = new LogicalRect(x + OuterMarginLeft(child), y + OuterMarginTop(child), child.Frame.Width, child.Frame.Height);
            cursor += childMain + mainGap + extraGap;
            planned.Children.Add(child);
        }

        foreach (PlannedNode child in outOfFlow)
        {
            planned.Children.Add(child);
        }

        LayoutOutOfFlowChildren(planned, style, contentWidth, contentHeight);
    }

    private void LayoutGrid(
        PlannedNode planned,
        IReadOnlyList<DuiNode> children,
        EffectiveStyle style,
        double contentWidth,
        double contentHeight)
    {
        TracksValue? columns = style.FinalValue("gridTemplateColumns") as TracksValue;
        TracksValue? rows = style.FinalValue("gridTemplateRows") as TracksValue;
        double columnGap = ResolveGap(style, "columnGap", contentWidth);
        double rowGap = ResolveGap(style, "rowGap", contentHeight);
        double[] columnSizes = ResolveTrackSizes(columns, contentWidth, columnGap);
        double[] rowSizes = ResolveTrackSizes(rows, contentHeight, rowGap);
        if (columnSizes.Length == 0)
        {
            columnSizes = [contentWidth];
        }

        if (rowSizes.Length == 0)
        {
            rowSizes = [contentHeight > 0 ? contentHeight : 0];
        }

        int autoRow = 1;
        int autoColumn = 1;
        foreach (DuiNode child in children)
        {
            int columnStart = GridInteger(child, "gridColumnStart") ?? autoColumn;
            int rowStart = GridInteger(child, "gridRowStart") ?? autoRow;
            int columnSpan = Math.Max(1, GridInteger(child, "gridColumnSpan") ?? 1);
            int rowSpan = Math.Max(1, GridInteger(child, "gridRowSpan") ?? 1);
            columnStart = Math.Clamp(columnStart, 1, columnSizes.Length);
            rowStart = Math.Clamp(rowStart, 1, rowSizes.Length);
            columnSpan = Math.Min(columnSpan, columnSizes.Length - columnStart + 1);
            rowSpan = Math.Min(rowSpan, rowSizes.Length - rowStart + 1);
            double x = columnSizes.Take(columnStart - 1).Sum() + columnGap * (columnStart - 1);
            double y = rowSizes.Take(rowStart - 1).Sum() + rowGap * (rowStart - 1);
            double width = columnSizes.Skip(columnStart - 1).Take(columnSpan).Sum() + columnGap * (columnSpan - 1);
            double height = rowSizes.Skip(rowStart - 1).Take(rowSpan).Sum() + rowGap * (rowSpan - 1);
            PlannedNode laidOut = LayoutNode(child, style, width, height);
            laidOut.Frame = new LogicalRect(x + laidOut.Frame.X, y + laidOut.Frame.Y, laidOut.Frame.Width, laidOut.Frame.Height);
            planned.Children.Add(laidOut);
            autoColumn = columnStart + columnSpan;
            if (autoColumn > columnSizes.Length)
            {
                autoColumn = 1;
                autoRow = Math.Min(rowSizes.Length, rowStart + 1);
            }
        }
    }

    private double[] ResolveTrackSizes(TracksValue? tracks, double available, double gap)
    {
        if (tracks is null || tracks.Tracks.Count == 0)
        {
            return [];
        }

        double[] sizes = new double[tracks.Tracks.Count];
        double fixedTotal = gap * Math.Max(0, sizes.Length - 1);
        double fractionTotal = 0;
        for (int index = 0; index < tracks.Tracks.Count; index += 1)
        {
            GridTrack track = tracks.Tracks[index];
            switch (track)
            {
                case LengthGridTrack length:
                    sizes[index] = LengthResolver.Resolve(
                        length.Length,
                        new LengthContext(environment.Width, environment.Height, environment.FontScale, 16, 16, available));
                    break;
                case FractionGridTrack fraction:
                    fractionTotal += fraction.Fraction;
                    break;
                case MinMaxGridTrack minMax when minMax.Min is LengthGridTrack minimum:
                    sizes[index] = LengthResolver.Resolve(
                        minimum.Length,
                        new LengthContext(environment.Width, environment.Height, environment.FontScale, 16, 16, available));
                    break;
                default:
                    sizes[index] = 0;
                    break;
            }

            fixedTotal += sizes[index];
        }

        double remaining = Math.Max(0, available - fixedTotal);
        for (int index = 0; index < tracks.Tracks.Count; index += 1)
        {
            if (tracks.Tracks[index] is FractionGridTrack fraction && fractionTotal > 0)
            {
                sizes[index] = remaining * fraction.Fraction / fractionTotal;
            }
            else if (tracks.Tracks[index] is MinMaxGridTrack minMax && minMax.Max is FractionGridTrack maxFraction && fractionTotal > 0)
            {
                sizes[index] = Math.Max(sizes[index], remaining * maxFraction.Fraction / fractionTotal);
            }
        }

        return sizes;
    }

    private void LayoutOutOfFlowChildren(PlannedNode planned, EffectiveStyle style, double contentWidth, double contentHeight)
    {
        foreach (PlannedNode child in planned.Children.Where(IsOutOfFlow))
        {
            double? left = PositionLength(child, "left", contentWidth);
            double? right = PositionLength(child, "right", contentWidth);
            double? top = PositionLength(child, "top", contentHeight);
            double? bottom = PositionLength(child, "bottom", contentHeight);
            double x = left ?? (right is null ? child.Frame.X : Math.Max(0, contentWidth - right.Value - child.Frame.Width));
            double y = top ?? (bottom is null ? child.Frame.Y : Math.Max(0, contentHeight - bottom.Value - child.Frame.Height));
            child.Frame = new LogicalRect(x, y, child.Frame.Width, child.Frame.Height);
        }
    }

    private static bool IsOutOfFlow(PlannedNode node) =>
        node.Style.Keyword("position") is "absolute" or "fixed";

    private double? PositionLength(PlannedNode node, string property, double basis)
    {
        StyleValue? value = node.Style.FinalValue(property);
        return value is null ? null : StyleResolver.ResolveLength(value, environment, node.Style, basis);
    }

    private string EvaluateText(DuiNode node)
    {
        List<string> parts = [];
        foreach (JsonElement part in node.TextParts)
        {
            EvaluationResult result = ExpressionEvaluator.Evaluate(part, environment.ExpressionInput, environment.Width);
            parts.Add(result.Known ? ExpressionEvaluator.AsDisplayText(result.Value) : "[unresolved]");
        }

        return string.Concat(parts);
    }

    private static string ApplyTextTransform(string text, string? transform) =>
        transform switch
        {
            "uppercase" => text.ToUpperInvariant(),
            "lowercase" => text.ToLowerInvariant(),
            "capitalize" => string.Join(" ", text.Split(' ').Select(word =>
                word.Length == 0 ? word : char.ToUpperInvariant(word[0]) + word[1..])),
            _ => text,
        };

    private bool HasUnresolvedPaintValue(EffectiveStyle style) =>
        style.Values.Values.Any(value => value.Placeholder);

    private string? FirstUnresolvedReason(EffectiveStyle style) =>
        style.Values.Values.FirstOrDefault(value => value.Placeholder)?.PlaceholderReason;

    private double ResolveGap(EffectiveStyle style, string property, double basis)
    {
        StyleValue? value = style.FinalValue(property) ?? style.FinalValue("gap");
        return value is null ? 0 : StyleResolver.ResolveLength(value, environment, style, basis);
    }

    private double Dimension(
        EffectiveStyle style,
        string property,
        double basis,
        RenderEnvironment renderEnvironment,
        EffectiveStyle effectiveStyle)
    {
        StyleValue? value = style.FinalValue(property);
        return value is LengthValue or ClampValue
            ? StyleResolver.ResolveLength(value, renderEnvironment, effectiveStyle, basis)
            : -1;
    }

    private double ApplyMinMax(
        double content,
        EffectiveStyle style,
        string minProperty,
        string maxProperty,
        double basis,
        double extras)
    {
        double minimum = Dimension(style, minProperty, basis, environment, style);
        double maximum = Dimension(style, maxProperty, basis, environment, style);
        if (minimum >= 0)
        {
            content = Math.Max(content, Math.Max(0, minimum - extras));
        }

        if (maximum >= 0)
        {
            content = Math.Min(content, Math.Max(0, maximum - extras));
        }

        return Math.Max(0, content);
    }

    private (double left, double right) HorizontalPadding(EffectiveStyle style, double basis)
    {
        bool rtl = style.Keyword("writingDirection") == "rtl";
        double start = StyleResolver.ResolveOptionalLength(style.FinalValue("paddingStart"), environment, style, basis);
        double end = StyleResolver.ResolveOptionalLength(style.FinalValue("paddingEnd"), environment, style, basis);
        return rtl ? (end, start) : (start, end);
    }

    private (double top, double bottom) VerticalPadding(EffectiveStyle style, double basis) =>
        (StyleResolver.ResolveOptionalLength(style.FinalValue("paddingTop"), environment, style, basis),
            StyleResolver.ResolveOptionalLength(style.FinalValue("paddingBottom"), environment, style, basis));

    private (double left, double right) HorizontalMargin(EffectiveStyle style, double basis)
    {
        bool rtl = style.Keyword("writingDirection") == "rtl";
        double start = MarginLength(style, "marginStart", basis);
        double end = MarginLength(style, "marginEnd", basis);
        return rtl ? (end, start) : (start, end);
    }

    private (double top, double bottom) VerticalMargin(EffectiveStyle style, double basis) =>
        (MarginLength(style, "marginTop", basis), MarginLength(style, "marginBottom", basis));

    private double MarginLength(EffectiveStyle style, string property, double basis)
    {
        StyleValue? value = style.FinalValue(property);
        if (value is KeywordValue keyword && keyword.Value == "auto")
        {
            return 0;
        }

        return StyleResolver.ResolveOptionalLength(value, environment, style, basis);
    }

    private double HorizontalBorderWidth(EffectiveStyle style, string side, double basis) =>
        BorderWidth(style, side, basis);

    private double VerticalBorderWidth(EffectiveStyle style, string side, double basis) =>
        BorderWidth(style, side, basis);

    private double BorderWidth(EffectiveStyle style, string side, double basis)
    {
        string property = $"border{char.ToUpperInvariant(side[0])}{side[1..]}Width";
        StyleValue? value = style.FinalValue(property) ?? style.FinalValue("borderWidth");
        return StyleResolver.ResolveOptionalLength(value, environment, style, basis);
    }

    private static double OuterMarginLeft(PlannedNode node) => 0;
    private static double OuterMarginRight(PlannedNode node) => 0;
    private static double OuterMarginTop(PlannedNode node) => 0;
    private static double OuterMarginBottom(PlannedNode node) => 0;

    private void ApplyPositionOffsets(PlannedNode planned, EffectiveStyle style, double width, double height)
    {
        string? position = style.Keyword("position");
        if (position is not "relative" and not "sticky")
        {
            return;
        }

        double x = planned.Frame.X;
        double y = planned.Frame.Y;
        double? left = PositionLength(planned, "left", width);
        double? right = PositionLength(planned, "right", width);
        double? top = PositionLength(planned, "top", height);
        double? bottom = PositionLength(planned, "bottom", height);
        if (left is not null)
        {
            x += left.Value;
        }
        else if (right is not null)
        {
            x -= right.Value;
        }

        if (top is not null)
        {
            y += top.Value;
        }
        else if (bottom is not null)
        {
            y -= bottom.Value;
        }

        planned.Frame = new LogicalRect(x, y, planned.Frame.Width, planned.Frame.Height);
    }

    private bool IsInlineLevel(DuiNode node, EffectiveStyle style) =>
        node.Kind == "text" || style.Keyword("display") is "inline" or "inline-block" or "inline-flex";

    private static int? GridInteger(DuiNode node, string property)
    {
        foreach (StyleDeclaration declaration in node.Style.Reverse())
        {
            if (declaration.Property == property && declaration.Value is NumberValue number)
            {
                return (int)number.Value;
            }
        }

        return null;
    }
}

internal static class DuiNodeStyleExtensions
{
    public static string? StyleKeyword(this DuiNode node, string property) =>
        node.Style.LastOrDefault(declaration => declaration.Property == property)?.Value is KeywordValue keyword
            ? keyword.Value
            : null;
}
