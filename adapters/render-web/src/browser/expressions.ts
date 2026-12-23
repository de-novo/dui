import {
  deepEqual,
  ExpressionProblem,
  isObject,
  Json,
  lookupPath,
  RenderScope,
  viewportMeets,
} from "./values.js";

export function evaluateExpr(expr: Json | undefined, scope: RenderScope): unknown {
  if (!expr) return undefined;
  switch (expr.kind) {
    case "literal":
      return expr.value;
    case "undefined":
      return undefined;
    case "slot": {
      const slot = scope.component.slots?.find((entry: Json) => entry.id === expr.slot);
      const direct = scope.slots[expr.slot] ?? (slot?.name ? scope.slots[slot.name] : undefined);
      const initial = direct !== undefined ? direct : evaluateExpr(slot?.initial, scope);
      return lookupPath(initial, expr.path);
    }
    case "context": {
      return lookupPath(scope.slots[expr.context], expr.path);
    }
    case "array":
      return (expr.items ?? []).map((item: Json) => evaluateExpr(item, scope));
    case "object": {
      const out: Record<string, unknown> = {};
      for (const [key, value] of Object.entries(expr.properties ?? {})) {
        out[key] = evaluateExpr(value as Json, scope);
      }
      return out;
    }
    case "record": {
      const base = expr.base ? evaluateExpr(expr.base, scope) : {};
      const out: Record<string, unknown> = isObject(base) ? { ...base } : {};
      for (const [key, value] of Object.entries(expr.fields ?? {})) {
        out[key] = evaluateExpr(value as Json, scope);
      }
      return out;
    }
    case "index":
    case "optionalIndex": {
      const object = evaluateExpr(expr.object, scope) as Record<string, unknown> | undefined;
      const key = evaluateExpr(expr.key, scope);
      if ((object === null || object === undefined) && expr.kind === "optionalIndex")
        return undefined;
      return object?.[String(key)];
    }
    case "conditional":
      return evaluateExpr(
        evaluateExpr(expr.condition, scope) ? expr.consequent : expr.alternate,
        scope,
      );
    case "unary": {
      const value = evaluateExpr(expr.value, scope);
      if (expr.operator === "!") return !value;
      if (expr.operator === "-") return -Number(value);
      if (expr.operator === "+") return +Number(value);
      return undefined;
    }
    case "binary": {
      const left = evaluateExpr(expr.left, scope) as any;
      const right = evaluateExpr(expr.right, scope) as any;
      switch (expr.operator) {
        case "===":
          return left === right;
        case "!==":
          return left !== right;
        case "==":
          return left == right;
        case "!=":
          return left != right;
        case "<":
          return left < right;
        case "<=":
          return left <= right;
        case ">":
          return left > right;
        case ">=":
          return left >= right;
        case "+":
          return left + right;
        case "-":
          return left - right;
        case "*":
          return left * right;
        case "/":
          return left / right;
        case "%":
          return left % right;
        case "&&":
          return left && right;
        case "||":
          return left || right;
        default:
          return undefined;
      }
    }
    case "viewportMatches": {
      return (
        (!expr.minWidth || viewportMeets("min-width", expr.minWidth, scope.input)) &&
        (!expr.maxWidth || viewportMeets("max-width", expr.maxWidth, scope.input))
      );
    }
    case "nodeValue":
    case "template":
      return undefined;
    case "opaque":
    default:
      return undefined;
  }
}

export const RESOLVABLE_EXPRESSION_KINDS = new Set([
  "literal",
  "undefined",
  "slot",
  "context",
  "array",
  "object",
  "record",
  "index",
  "optionalIndex",
  "conditional",
  "unary",
  "binary",
  "viewportMatches",
]);

export function expressionProblem(expr: Json | undefined): ExpressionProblem | undefined {
  if (!expr || RESOLVABLE_EXPRESSION_KINDS.has(String(expr.kind))) return undefined;
  let subject = "expression";
  switch (expr.kind) {
    case "template":
    case "renderFunction":
      subject = "render";
      break;
    case "nodeValue":
      subject = "element";
      break;
    case "function":
    case "call":
    case "program":
      subject = "function";
      break;
    case "registryClass":
    case "cva":
    case "tailwindMerge":
      subject = "class";
      break;
    case "staticAsset":
      subject = "static asset";
      break;
    case "viewportMedia":
    case "viewportWidth":
    case "viewportHeight":
      subject = "viewport";
      break;
    case "project":
    case "selectRows":
    case "entries":
    case "mapPairs":
    case "item":
    case "binding":
    case "builtin":
      subject = "value";
      break;
  }
  const text = typeof expr.text === "string" && expr.text ? expr.text : `${subject} expression`;
  return {
    text,
    reason: `${text} - unproven: the expression cannot be proven from the extracted facts`,
    subject,
  };
}

export function placeholderLabel(subject: string): string {
  return `? ${subject}`;
}

export function addPlaceholderDiagnostics(element: HTMLElement, reason: string): void {
  for (const attribute of ["title", "aria-description"] as const) {
    const existing = element.getAttribute(attribute);
    if (!existing) element.setAttribute(attribute, reason);
    else if (!existing.split("\n").includes(reason))
      element.setAttribute(attribute, `${existing}\n${reason}`);
  }
}

export function textOnlyElement(element: HTMLElement): boolean {
  return (
    element instanceof HTMLOptionElement ||
    (element.namespaceURI === "http://www.w3.org/2000/svg" &&
      (element.localName === "text" || element.localName === "tspan"))
  );
}

export function interactionActive(kind: string, element: HTMLElement): boolean {
  if (kind === "hover") return element.matches(":hover");
  if (kind === "focus") return element.matches(":focus") || element.matches(":focus-within");
  if (kind === "pressed") return element.matches(":active");
  if (kind === "disabled") return element.matches(":disabled");
  return false;
}

/** The declarations of `node` that style its selected text, as an element of their own. */
export function highlightStyle(node: Json, scope: RenderScope): Json | undefined {
  const style = (node.style ?? []).flatMap((declaration: Json) => {
    const when = declaration.when as Json | undefined;
    if (when?.highlight !== "selection") return [];
    const { highlight: _, ...rest } = when;
    const condition = Object.keys(rest).length > 0 ? rest : undefined;
    if (!conditionActive(condition, document.body, scope)) return [];
    return [{ ...declaration, when: condition }];
  });
  return style.length > 0 ? { kind: "element", tag: "span", style } : undefined;
}

/** The UTF-16 index of UTF-8 byte `offset` in `text`, on a character boundary. */
export function utf16Index(text: string, offset: number): number {
  let bytes = 0;
  let index = 0;
  for (const ch of text) {
    if (bytes >= offset) break;
    const point = ch.codePointAt(0) ?? 0;
    bytes += point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
    index += ch.length;
  }
  return index;
}

/** Selects the text the model's selected-text state names, with a DOM `Range`. */
export function selectModelText(selection: Json | undefined, textNodes: Map<string, Text>): void {
  if (!selection) return;
  const start = textNodes.get(selection.start?.node);
  const end = textNodes.get(selection.end?.node);
  if (!start || !end) return;
  const range = document.createRange();
  range.setStart(start, utf16Index(start.data, Number(selection.start.offset)));
  range.setEnd(end, utf16Index(end.data, Number(selection.end.offset)));
  const selected = window.getSelection();
  selected?.removeAllRanges();
  selected?.addRange(range);
}

export function conditionActive(
  condition: Json | undefined,
  element: HTMLElement,
  scope: RenderScope,
): boolean {
  if (!condition) return true;
  // A highlight style applies to the selected text, through a `::selection` rule, never to
  // the element itself.
  if (condition.highlight) return false;
  if (condition.minWidth && !viewportMeets("min-width", condition.minWidth, scope.input))
    return false;
  if (condition.maxWidth && !viewportMeets("max-width", condition.maxWidth, scope.input))
    return false;
  if (condition.interaction && !interactionActive(condition.interaction, element)) return false;
  if (condition.colorScheme) {
    const forced = (scope.input as { colorScheme?: string }).colorScheme;
    const dark = forced === "dark";
    if ((condition.colorScheme === "dark") !== dark) return false;
  }
  if (condition.expr) {
    const value = evaluateExpr(condition.expr, scope);
    if ("equals" in condition && condition.equals !== undefined) {
      if (!deepEqual(value, condition.equals)) return false;
    } else if (!value) {
      return false;
    }
  }
  return true;
}
