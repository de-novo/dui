// The argument labels of a Swift function or initializer, as its name in the documentation
// lists them: `init(_:value:in:)` has `_`, `value` and `in`.

/// Labels that do not change the picture: identity, actions, services and the keyboard.
export const SILENT = /^(action|actionHandler|selectedElementDidChangeHandler|role|comment|bundle|tableName|onEditingChanged|onCommit|onIncrement|onDecrement|handler|identifier|discoverabilityTitle|target|delegate|coder|id|store|userInfo|propertyList|alternates|input|modifierFlags|primaryAction|viewControllerProvider|payloadAction|onPaste|onDocumentOpen|payloadType|supportedContentTypes|contentType|value|tag|sources|prepareDocument|prepareDocumentURL|for|isPresented|onDismiss|activation|destination|columnCustomization|sortOrder|comparator|sortUsing|subject|frame|reuseIdentifier|nibName|compatibleWith|cellType|imageLiteralResourceName)$/;

export function labelsOf(name) {
  const [, labels] = name.match(/\(([^()]*)\)$/) ?? [];
  return labels === undefined ? [] : labels.split(":").slice(0, -1);
}
