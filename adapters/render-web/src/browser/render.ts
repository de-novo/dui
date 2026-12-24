import {
  builtCustomPropertyNames,
  drawingAssets,
  drawsChildren,
  drawStrokesApart,
  ensureBuiltCustomPropertyCss,
  ensureRendererCss,
  growTableColumns,
  trimLetterSpacingEdges,
  roundTextWidths,
  serveItemsInOrder,
  raisePaintedTopLayers,
  magnifyLensRows,
  clearInteractiveFrames,
  frameInteractiveAreas,
  clearGlyphRounding,
  roundGlyphAdvances,
  clearDecorationLayers,
  paintOnDecorationAreas,
  hostDrawing,
  installSymbolFonts,
  Json,
  keywordCss,
  MODEL_ROOT_ATTRIBUTE,
  MotionRecord,
  normalizeInput,
  paintDrawing,
  pseudoRule,
  readElementScroll,
  RenderedElement,
  RenderInput,
  RenderScope,
  replayCanvasFrame,
  restoreElementScroll,
  stackLaneGrids,
  StyleValues,
  symbolNode,
  unverifiedScreenMarker,
} from "./values.js";
import {
  addPlaceholderDiagnostics,
  conditionActive,
  evaluateExpr,
  expressionProblem,
  highlightStyle,
  placeholderLabel,
  selectModelText,
  textOnlyElement,
} from "./expressions.js";
import { computeStyleValues, resolveStyleValue } from "./style-values.js";
import {
  addUnprovenFontFamilyEvidence,
  clearUncertainPositionStyles,
  containUncertainPercentTransform,
  markRegionPlaceholders,
  neutralizeUncertainPosition,
  positionUnresolvedLabels,
  setFontEvidenceDataset,
  setPositioningDataset,
  unprovenScreenFontFamilies,
  unresolvedDataset,
  updateUnresolvedLabel,
} from "./diagnostics.js";
import { foregroundOverlay } from "./fills.js";
import { PSEUDO_BOXES } from "./shapes.js";
import { applyReplacedContentFit, neutralizeUnprovenReplacedSize } from "./replaced.js";
import { layoutMulticolContainers } from "./multicol.js";
import { applyResolvedStyle, clearSolidPaint } from "./apply-style.js";
import { turnImages } from "./image-turn.js";
import {
  applyInlineStyleProp,
  childNamespaceContext,
  createElementForTag,
  elementUnresolvedIssues,
  inlinePositioningOverrides,
  NamespaceContext,
  placeholder,
  roleTag,
} from "./elements.js";
import {
  applyImageFallbackDimensions,
  applyObservedControlState,
  applyProps,
  applyUnresolvedPropDiagnostics,
  applyUnresolvedSelectValue,
  CANVAS_UNRENDERABLE_REASON,
  canvasFallbackDimensions,
  copyImageLayoutToPlaceholder,
  imageFallbackDimensions,
  observedControlProp,
  recordedRemoteImageUrl,
  remoteCopyUrls,
  unrenderableCanvasReason,
} from "./props.js";
import { createMotion, stateMotionUpdaters } from "./motion.js";
import {
  applyDocumentColorScheme,
  applyDocumentRootFontSize,
  bodyStyleForInheritance,
  carryRootStyle,
  executedDocumentUrl,
  htmlStyleForInheritance,
  installDocumentFontFaces,
  markResourceUnresolved,
  propagateCanvasBackground,
} from "./document.js";

export function renderModel(model: Json, mount: HTMLElement, rawInput?: RenderInput): void {
  ensureRendererCss();
  ensureBuiltCustomPropertyCss(model);
  let focused: HTMLElement | undefined;
  // The first DOM text of each model text node, where a selection can start or end.
  const textNodes = new Map<string, Text>();
  const input = normalizeInput(rawInput);
  const unprovenFonts = unprovenScreenFontFamilies(model);
  const fontsSettled = installDocumentFontFaces(model, input);
  const symbolFontsSettled = installSymbolFonts(model, input.assetBaseUrl);
  applyDocumentRootFontSize(model, input);
  applyDocumentColorScheme(model, input);
  const component = input.component
    ? model.components?.find((entry: Json) => entry.id === input.component)
    : model.components?.[0];
  mount.textContent = "";
  if (!component) {
    mount.append(placeholder("missing component", "", "component"));
    return;
  }
  const tokens = new Map<string, Json>(
    (model.tokens ?? []).map((token: Json) => [token.id, token]),
  );
  const customProperties = builtCustomPropertyNames(model);
  const layoutReadUnknown = (model.diagnostics ?? []).some(
    (entry: Json) => entry?.code === "layout-read-unknown",
  );
  const slots: Record<string, unknown> = { ...input.slots };
  for (const slot of component.slots ?? []) {
    if (!(slot.id in slots))
      slots[slot.id] = evaluateExpr(slot.initial, { component, slots, input });
    if (!(slot.name in slots)) slots[slot.name] = slots[slot.id];
  }
  const scope: RenderScope = {
    component,
    slots,
    input,
    remoteResourceUrls: remoteCopyUrls(model),
  };
  const rendered: RenderedElement[] = [];
  const canvasBudget = { remaining: 8 };
  const targets = new Map<string, HTMLElement>();
  const motions: MotionRecord[] = [];
  // Drawings that paint among the children of their element, which are drawn once those are.
  const hostedDrawings: { element: HTMLElement; drawing: Json }[] = [];
  let pendingImageLoads = 0;
  let resolveImagesSettled: () => void = () => undefined;
  const imagesSettled = new Promise<void>((resolve) => {
    resolveImagesSettled = resolve;
  });
  const imageSettled = () => {
    pendingImageLoads -= 1;
    if (pendingImageLoads === 0) resolveImagesSettled();
  };
  const lazyImages: { image: HTMLImageElement; settle: () => void }[] = [];
  /** Boxes the model puts in the top layer; they are shown as popovers once mounted. */
  const topLayers: HTMLElement[] = [];
  const executedDocument = executedDocumentUrl(model);
  const resourceLoads: Promise<void>[] = [];
  const labelLayer = document.createElement("div");
  labelLayer.className = "dui-unresolved-layer";
  let rootElement: Element | null = null;

  const reapply = () => {
    clearDecorationLayers(mount);
    clearGlyphRounding(mount);
    clearInteractiveFrames(mount);
    if (rootElement) carryRootStyle(rootElement);
    for (const entry of rendered) {
      const computed = computeStyleValues(
        entry.node,
        entry.element,
        entry.parentValues,
        entry.scope,
        tokens,
        customProperties,
        layoutReadUnknown,
      );
      addUnprovenFontFamilyEvidence(computed.values, computed.unresolved, unprovenFonts);
      containUncertainPercentTransform(computed.values, computed.unresolved);
      neutralizeUncertainPosition(
        computed.values,
        computed.unresolved,
        computed.positioningUnknown,
        inlinePositioningOverrides(entry.node, entry.scope),
      );
      applyResolvedStyle(
        entry.element,
        computed.values,
        input,
        entry.node.role,
        computed.unresolved,
        entry.node.marker as Json | undefined,
      );
      applyReplacedContentFit(
        entry.element,
        entry.node,
        computed.values,
        input,
        entry.scope,
        computed.unresolved,
      );
      applyInlineStyleProp(entry.element, entry.node, entry.scope);
      clearUncertainPositionStyles(entry.element, computed.unresolved);
      if (entry.presenceUnproven) {
        clearSolidPaint(entry.element);
      }
      neutralizeUnprovenReplacedSize(
        entry.element,
        entry.node,
        computed.values,
        computed.unresolved,
      );
      applyImageFallbackDimensions(entry, computed.values);
      const unresolved = elementUnresolvedIssues(entry.node, computed.unresolved);
      entry.unresolved = unresolved;
      const hasUnresolvedVisibility = unresolved.some((issue) => issue.property === "visibility");
      entry.element.dataset.duiUnresolved = unresolvedDataset(unresolved);
      setFontEvidenceDataset(entry.element, unresolved);
      setPositioningDataset(entry.element, unresolved);
      entry.element.classList.toggle(
        "dui-unresolved",
        (input.unresolvedLabels && unresolved.length > 0) || hasUnresolvedVisibility,
      );
      updateUnresolvedLabel(entry.label, unresolved, input.unresolvedLabels);
    }
    frameInteractiveAreas(mount);
    if (!input.nativeColumns) layoutMulticolContainers(mount);
    drawStrokesApart(mount);
    stackLaneGrids(mount);
    growTableColumns(mount);
    trimLetterSpacingEdges(mount);
    roundTextWidths(mount);
    roundGlyphAdvances(mount);
    serveItemsInOrder(mount);
    paintOnDecorationAreas(mount);
    raisePaintedTopLayers(mount);
    magnifyLensRows(mount);
    markRegionPlaceholders(mount);
    positionUnresolvedLabels(rendered, labelLayer, mount);
    propagateCanvasBackground(model, rootElement, scope, tokens);
    for (const record of motions) {
      const updater = stateMotionUpdaters.get(record);
      updater?.();
    }
  };

  const replaceImageWithPlaceholder = (image: HTMLImageElement, node: Json): void => {
    if (!image.parentNode) return;
    const replacement = placeholder(
      "image asset failed to load",
      String(node.location?.file ?? ""),
      "image",
    );
    copyImageLayoutToPlaceholder(image, replacement);
    image.parentNode.replaceChild(replacement, image);
    const entry = rendered.find((candidate) => candidate.element === image);
    if (entry) entry.element = replacement;
    if (node.id) targets.set(node.id, replacement);
    reapply();
  };

  const watchImageAsset = (image: HTMLImageElement, node: Json): void => {
    const lazyIntersection = evaluateExpr(
      node.props?.["data-dui-lazy-intersection"] as Json,
      scope,
    );
    const counted =
      image.getAttribute("loading")?.toLowerCase() !== "lazy" ||
      lazyIntersection === "intersecting";
    if (counted) pendingImageLoads += 1;
    let settled = false;
    const settle = () => {
      if (settled) return;
      settled = true;
      if (counted) imageSettled();
    };
    const failed = () => {
      if (settled) return;
      replaceImageWithPlaceholder(image, node);
      settle();
    };
    if (counted && image.getAttribute("loading")?.toLowerCase() === "lazy")
      lazyImages.push({ image, settle });
    image.addEventListener("error", failed, { once: true });
    image.addEventListener("load", settle, { once: true });
    window.addEventListener(
      "load",
      () => {
        if (settled || !image.complete) return;
        if (image.naturalWidth > 0) settle();
        else failed();
      },
      { once: true },
    );
    queueMicrotask(() => {
      if (settled || !image.complete) return;
      if (image.naturalWidth > 0) settle();
      else failed();
    });
  };

  // Executed `<link>` hrefs are the document's own URLs, as in a browser. They load only when
  // this page runs at the executed document's origin, which the renderer serves from the
  // recorded build output. Otherwise, and when a served file fails to load, the link is
  // marked unresolved on the element and on the document.
  const watchExecutedResource = (link: HTMLLinkElement): void => {
    if (!executedDocument) return;
    const href = link.getAttribute("href");
    if (!href) return;
    const unresolved = (reason: string) => {
      link.dataset.duiExecutedHref = href;
      link.removeAttribute("href");
      markResourceUnresolved(link, href, reason, input.unresolvedLabels);
    };
    if (!(executedDocument instanceof URL)) {
      unresolved(executedDocument.problem);
      return;
    }
    let resolved: URL;
    try {
      resolved = new URL(href, executedDocument);
    } catch {
      unresolved("href is not a valid URL");
      return;
    }
    // Only stylesheets change what is drawn. Other links (icons, preloads) keep the
    // document's URL and are not loaded or marked.
    if (!link.relList.contains("stylesheet")) return;
    const remote = resolved.origin !== executedDocument.origin;
    // A remote stylesheet loads only from the copy dui recorded for it, which the renderer
    // answers when it serves the executed document's origin (#935). It is never fetched.
    if (window.location.origin !== executedDocument.origin) {
      unresolved(
        remote
          ? "remote stylesheets load only from recorded copies, which this renderer does not serve"
          : "the executed document origin is not served to this renderer",
      );
      return;
    }
    resourceLoads.push(
      new Promise<void>((resolve) => {
        link.addEventListener("load", () => resolve(), { once: true });
        link.addEventListener("error", () => resolve(), { once: true });
      }),
    );
    link.addEventListener(
      "error",
      () =>
        markResourceUnresolved(
          link,
          href,
          remote
            ? "no recorded copy of this remote stylesheet could be loaded"
            : "the served file could not be loaded",
          input.unresolvedLabels,
        ),
      { once: true },
    );
  };

  const renderNode = (
    node: Json,
    parentValues: StyleValues,
    textOnlyHost?: HTMLElement,
    parentNamespace: NamespaceContext = "html",
  ): Node => {
    if (node.kind === "text") {
      const fragment = document.createDocumentFragment();
      let text = "";
      const flushText = () => {
        if (!text) return;
        const shown = document.createTextNode(text);
        fragment.append(shown);
        if (typeof node.id === "string" && !textNodes.has(node.id)) textNodes.set(node.id, shown);
        text = "";
      };
      for (const part of node.parts ?? []) {
        const problem = expressionProblem(part as Json);
        if (problem) {
          flushText();
          if (textOnlyHost) {
            addPlaceholderDiagnostics(textOnlyHost, problem.reason);
            fragment.append(document.createTextNode(placeholderLabel(problem.subject)));
          } else {
            fragment.append(
              placeholder(problem.reason, String(node.location?.file ?? ""), problem.subject),
            );
          }
          continue;
        }
        const value = evaluateExpr(part as Json, scope);
        if (value === undefined || value === null) continue;
        text += typeof value === "string" ? value : JSON.stringify(value);
      }
      flushText();
      return fragment;
    }
    if (node.kind === "placeholder") {
      const subject =
        typeof node.subject === "string" && node.subject ? node.subject : "placeholder";
      const reason = String(node.reason ?? "placeholder");
      if (textOnlyHost) {
        addPlaceholderDiagnostics(textOnlyHost, reason);
        return document.createTextNode(placeholderLabel(subject));
      }
      return placeholder(reason, String(node.location?.file ?? ""), subject);
    }
    if (node.kind === "fragment") {
      const fragment = document.createDocumentFragment();
      for (const child of node.children ?? [])
        fragment.append(renderNode(child, parentValues, textOnlyHost, parentNamespace));
      return fragment;
    }
    if (node.symbol) {
      const from = { syntax: "userAgent", text: "symbol", location: node.location };
      const drawn = symbolNode(node, from);
      return drawn
        ? renderNode(drawn, parentValues, textOnlyHost, parentNamespace)
        : placeholder(
            "no picture of this symbol",
            String(node.location?.file ?? ""),
            String(node.symbol.name),
          );
    }
    const imageNode = node.tag === "img" || node.role === "image";
    const imageAsset = imageNode ? evaluateExpr(node.props?.assetSrc as Json, scope) : undefined;
    const missingImageBytes =
      imageNode &&
      !(
        (typeof imageAsset === "string" &&
          imageAsset.length > 0 &&
          scope.input.assetBaseUrl.length > 0) ||
        recordedRemoteImageUrl(node, scope) !== undefined
      );
    const recorded =
      node.tag === "canvas" && node.props?.["data-dui-canvas-status"]?.value === "recorded";
    // A drawing in the model is drawn from the model; the recorded frame is the fallback.
    const hosted = node.drawing && drawsChildren(node.drawing);
    const drawn = node.drawing && !hosted ? paintDrawing(document, node.drawing) : undefined;
    if (drawn) {
      const base = scope.input.assetBaseUrl;
      resourceLoads.push(
        drawingAssets(document, node.drawing, base).then((pictures) => {
          if (pictures.size) paintDrawing(document, node.drawing, pictures, drawn);
        }),
      );
    }
    const frame =
      drawn ?? (recorded ? replayCanvasFrame(document, node.props, canvasBudget) : undefined);
    const canvasReason =
      drawn || hosted
        ? undefined
        : recorded && !frame
          ? CANVAS_UNRENDERABLE_REASON
          : unrenderableCanvasReason(node, scope);
    const childlessPackageBoundary =
      typeof node.module === "string" &&
      node.module.length > 0 &&
      !node.role &&
      !(node.children?.length ?? 0) &&
      parentNamespace === "html";
    const element =
      frame ??
      (missingImageBytes
        ? placeholder(
            "image bytes were not materialized",
            String(node.location?.file ?? ""),
            "image",
          )
        : canvasReason
          ? placeholder(
              `unrenderable (${canvasReason})`,
              String(node.location?.file ?? ""),
              "canvas",
            )
          : childlessPackageBoundary
            ? placeholder(
                "package component implementation is not described",
                String(node.location?.file ?? ""),
                typeof node.tag === "string" && node.tag ? node.tag : "component",
              )
            : createElementForTag(
                node.kind === "layer" || hosted ? "div" : roleTag(node, parentNamespace),
                parentNamespace,
              ));
    element.dataset.duiNode = node.id;
    if (typeof node.module === "string" && node.module) element.dataset.duiModule = node.module;
    if (missingImageBytes && typeof node.tag === "string")
      element.dataset.duiReplacedTag = node.tag.toUpperCase();
    if (node.id) targets.set(node.id, element);
    if (hosted && element instanceof HTMLElement)
      hostedDrawings.push({ element, drawing: node.drawing });
    applyProps(element, node, scope);
    // Generated strings are data. Never interpolate them into a style sheet.
    for (const side of ["before", "after"] as const) {
      // A generated box is drawn as a child below; its text must not appear twice.
      const text = node.generatedBoxes ? undefined : node.generatedText?.[side]?.text;
      if (typeof text === "string" && text) element.setAttribute("data-dui-" + side, text);
    }
    if (missingImageBytes || canvasReason || childlessPackageBoundary)
      element.classList.add("dui-placeholder");
    if (!missingImageBytes && element instanceof HTMLImageElement) watchImageAsset(element, node);
    if (element instanceof HTMLLinkElement) watchExecutedResource(element);
    applyUnresolvedPropDiagnostics(element, node);
    applyUnresolvedSelectValue(element, node);

    const computed = computeStyleValues(
      node,
      element,
      parentValues,
      scope,
      tokens,
      customProperties,
      layoutReadUnknown,
    );
    addUnprovenFontFamilyEvidence(computed.values, computed.unresolved, unprovenFonts);
    const topLayer = keywordCss(computed.values.topLayer);
    if (topLayer === "auto" && element instanceof HTMLElement) topLayers.push(element);
    containUncertainPercentTransform(computed.values, computed.unresolved);
    neutralizeUncertainPosition(
      computed.values,
      computed.unresolved,
      computed.positioningUnknown,
      inlinePositioningOverrides(node, scope),
    );
    const childValues = computed.values;
    const label = document.createElement("small");
    label.className = "dui-unresolved-label";
    label.hidden = true;
    const imageFallback = imageNode
      ? imageFallbackDimensions(node, scope)
      : canvasReason
        ? canvasFallbackDimensions(node, scope)
        : undefined;
    const renderedEntry: RenderedElement = {
      element,
      node,
      parentValues,
      scope,
      label,
    };
    if (imageFallback) {
      renderedEntry.imageFallbackWidth = imageFallback.width;
      renderedEntry.imageFallbackHeight = imageFallback.height;
    }
    renderedEntry.presenceUnproven = childlessPackageBoundary;
    rendered.push(renderedEntry);
    applyResolvedStyle(
      element,
      computed.values,
      input,
      node.role,
      computed.unresolved,
      node.marker as Json | undefined,
    );
    for (const [key, pseudo] of PSEUDO_BOXES) {
      const box = node.generatedBoxes?.[key] as Json | undefined;
      if (!box) continue;
      // The box's style is resolved on a scratch child like any element, then moved to a
      // rule the browser applies to the pseudo-element.
      const scratch = document.createElement("span");
      element.append(scratch);
      const own = computeStyleValues(
        box,
        scratch,
        childValues,
        scope,
        tokens,
        customProperties,
        layoutReadUnknown,
      );
      applyResolvedStyle(scratch, own.values, input, undefined, own.unresolved, undefined);
      scratch.remove();
      pseudoRule(element, pseudo, scratch.style);
      computed.unresolved.push(...own.unresolved);
    }
    const highlight = highlightStyle(node, scope);
    if (highlight) {
      // Only the declared properties go into the rule: what it leaves out the browser takes
      // from the parent's highlight or the text (CSS Pseudo 4 §3.5).
      const scratch = document.createElement("span");
      element.append(scratch);
      const own = computeStyleValues(
        highlight,
        scratch,
        {},
        scope,
        tokens,
        customProperties,
        layoutReadUnknown,
      );
      applyResolvedStyle(scratch, own.values, input, undefined, own.unresolved, undefined);
      scratch.remove();
      pseudoRule(element, "selection", scratch.style);
      computed.unresolved.push(...own.unresolved);
    }
    applyReplacedContentFit(element, node, computed.values, input, scope, computed.unresolved);
    applyInlineStyleProp(element, node, scope);
    const foreground = foregroundOverlay(
      element,
      node,
      computed.values,
      input,
      computed.unresolved,
    );
    clearUncertainPositionStyles(element, computed.unresolved);
    if (renderedEntry.presenceUnproven) {
      clearSolidPaint(element);
    }
    neutralizeUnprovenReplacedSize(element, node, computed.values, computed.unresolved);
    applyImageFallbackDimensions(renderedEntry, computed.values);
    const unresolved = elementUnresolvedIssues(node, computed.unresolved);
    const hasUnresolvedVisibility = unresolved.some((issue) => issue.property === "visibility");
    element.dataset.duiUnresolved = unresolvedDataset(unresolved);
    setFontEvidenceDataset(element, unresolved);
    setPositioningDataset(element, unresolved);
    element.classList.toggle(
      "dui-unresolved",
      (input.unresolvedLabels && unresolved.length > 0) || hasUnresolvedVisibility,
    );
    const childTextOnlyHost = textOnlyHost ?? (textOnlyElement(element) ? element : undefined);
    const childNamespace = childNamespaceContext(element);
    // Canvas children are fallback content that a browser with canvas support never paints.
    // The content list of a flex or grid `::before` or `::after` box is one anonymous block
    // item (CSS Generated Content 3 §2), which a plain block wrapper reproduces.
    const holder =
      (node.tag === "dui:before" || node.tag === "dui:after") &&
      /^(inline-)?(flex|grid)$/.test(element.style.display)
        ? element.appendChild(document.createElement("div"))
        : element;
    if (!canvasReason && !frame)
      for (const child of [
        node.generatedBoxes?.before,
        ...(node.children ?? []),
        node.generatedBoxes?.after,
      ].filter(Boolean))
        holder.append(renderNode(child, childValues, childTextOnlyHost, childNamespace));
    if (foreground) element.append(foreground);
    if (element instanceof HTMLSelectElement) {
      const value = evaluateExpr(node.props?.value as Json, scope);
      if (typeof value === "string" || typeof value === "number") element.value = String(value);
    }
    applyObservedControlState(element, node, scope);
    if (observedControlProp(node, scope, "focused") !== undefined) focused = element;
    updateUnresolvedLabel(label, unresolved, input.unresolvedLabels);
    labelLayer.append(label);
    return element;
  };

  const documentValues: StyleValues = {};
  const tokensForDocument = tokens;
  for (const declarations of [htmlStyleForInheritance(model), bodyStyleForInheritance(model)]) {
    for (const declaration of declarations) {
      if (declaration.property !== "color") continue;
      if (!conditionActive(declaration.when, document.body, scope)) continue;
      const resolved = resolveStyleValue(declaration.value, "color", {}, tokensForDocument);
      if (resolved.value) documentValues.color = resolved.value;
    }
  }
  const renderedRoot = renderNode(component.root, documentValues);
  const selectText = () => selectModelText(model.textSelection, textNodes);
  const documentRootScope = renderedRoot instanceof Element ? renderedRoot : mount;
  documentRootScope.setAttribute(MODEL_ROOT_ATTRIBUTE, "");
  mount.append(renderedRoot, labelLayer);
  // `topLayer: auto` is a box of the top layer (CSS Position 4 §3): an open manual popover is
  // one, without the backdrop a modal dialog adds. Its own styles replace those of the popover.
  for (const element of topLayers) {
    if (!element.hasAttribute("popover")) element.setAttribute("popover", "manual");
    element.showPopover();
  }
  // The element that has the focus shows its text cursor, and its ring when it has one.
  focused?.focus({ preventScroll: true });
  selectText();
  const unverifiedMarker = unverifiedScreenMarker(model);
  if (unverifiedMarker) mount.append(unverifiedMarker);
  rootElement = mount.firstElementChild;
  reapply();
  for (const motion of model.motion ?? []) {
    const element = targets.get(motion.target);
    if (!element) continue;
    const record = createMotion(motion, element, scope, reapply);
    if (record) motions.push(record);
  }

  const events = [
    "mouseover",
    "mouseout",
    "mousedown",
    "mouseup",
    "focusin",
    "focusout",
    "scroll",
    "resize",
  ];
  for (const name of events) window.addEventListener(name, reapply, true);
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", reapply);
  (window as any).__duiRenderWeb = {
    reapply,
    /** The reasons for everything this renderer left out. */
    unresolvedReasons(): string[] {
      const reasons = rendered.flatMap((entry) =>
        (entry.unresolved ?? []).map((issue) => `${issue.property ?? issue.text}: ${issue.reason}`),
      );
      return [...new Set(reasons)];
    },
    setMotionTime(id: string, time: number) {
      const record = motions.find((entry) => entry.motion.id === id);
      if (!record || !record.started) return false;
      record.animation.pause();
      record.animation.currentTime = time;
      return true;
    },
    motionStarted(id: string) {
      return motions.find((entry) => entry.motion.id === id)?.started === true;
    },
  };
  // A lazy image this page does not render (for example inside `display: none`) never
  // intersects the viewport, so the browser never fetches it (HTML "lazy loading" steps). It
  // is drawn exactly as the browser draws it, with no box, and stops holding the capture.
  for (const { image, settle } of lazyImages)
    if (!image.complete && image.getClientRects().length === 0) settle();
  if (pendingImageLoads === 0) resolveImagesSettled();
  (window as any).__duiRenderSettled = Promise.all([
    imagesSettled,
    fontsSettled,
    symbolFontsSettled,
    ...resourceLoads,
  ]).then(async () => {
    reapply();
    await turnImages(rendered, (node, entryScope) =>
      Number(evaluateExpr(node.props?.intrinsicOrientation as Json, entryScope) ?? 1),
    );
    reapply();
    for (const { element, drawing } of hostedDrawings)
      await hostDrawing(element, drawing, targets, input.assetBaseUrl);
    // Restore once, after resources settle. Reapplying on scroll would fight the user.
    if (!(executedDocument instanceof URL)) return;
    let moved = false;
    for (const { node, element } of rendered) {
      const offset = readElementScroll(model.executedDocument, node.props);
      if (!offset || node.tag === "body" || node.tag === "html") continue;
      const restored = restoreElementScroll(element, offset);
      element.dataset.duiScrollStatus = restored ? "restored" : "unresolved";
      moved ||= restored;
    }
    if (moved) positionUnresolvedLabels(rendered, labelLayer, mount);
  });
  (window as any).__duiRenderReady = true;
}

export function installDocument(name: string, model: Json, input?: RenderInput): void {
  const mount = document.getElementById(name);
  if (!mount) throw new Error(`missing #${name}`);
  renderModel(model, mount, input);
}

export function embeddedJson(id: string): unknown {
  const element = document.getElementById(id);
  if (!element) return undefined;
  return JSON.parse(element.textContent ?? "null");
}

export function renderEmbedded(): void {
  const model = embeddedJson("dui-model") as Json;
  const input = (embeddedJson("dui-input") ?? {}) as RenderInput;
  installDocument("dui-target", model, input);
}

if (typeof window !== "undefined") {
  (window as any).DuiRenderWeb = {
    renderModel,
    installDocument,
    renderEmbedded,
  };
  if (document.getElementById("dui-model")) renderEmbedded();
}
