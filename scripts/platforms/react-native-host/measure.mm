// The opt-in oracle calls the C API shipped inside react-native. Foundation only
// handles the JSON interchange. No dui rule, property or layout code enters here.
#import <Foundation/Foundation.h>
#include <yoga/Yoga.h>
#include <map>
#include <string>

using std::map;
using std::string;

static void setStyle(YGNodeRef node, const string &key, id value) {
  static const map<string, YGFlexDirection> directions{
      {"row", YGFlexDirectionRow}, {"column", YGFlexDirectionColumn},
      {"row-reverse", YGFlexDirectionRowReverse}, {"column-reverse", YGFlexDirectionColumnReverse}};
  static const map<string, YGAlign> align{
      {"flex-start", YGAlignFlexStart}, {"flex-end", YGAlignFlexEnd},
      {"center", YGAlignCenter}, {"stretch", YGAlignStretch}};
  static const map<string, YGJustify> justify{
      {"center", YGJustifyCenter}, {"space-between", YGJustifySpaceBetween},
      {"space-around", YGJustifySpaceAround}, {"space-evenly", YGJustifySpaceEvenly}};
  static const map<string, YGEdge> sides{
      {"", YGEdgeAll}, {"Start", YGEdgeStart}, {"End", YGEdgeEnd},
      {"Top", YGEdgeTop}, {"Bottom", YGEdgeBottom},
      {"Horizontal", YGEdgeHorizontal}, {"Vertical", YGEdgeVertical}};
  static const map<string, YGGutter> gutters{
      {"gap", YGGutterAll}, {"rowGap", YGGutterRow}, {"columnGap", YGGutterColumn}};
  static const map<string, void (*)(YGNodeRef, float)> points{
      {"width", YGNodeStyleSetWidth}, {"height", YGNodeStyleSetHeight},
      {"minWidth", YGNodeStyleSetMinWidth}, {"maxWidth", YGNodeStyleSetMaxWidth},
      {"minHeight", YGNodeStyleSetMinHeight}, {"maxHeight", YGNodeStyleSetMaxHeight},
      {"flex", YGNodeStyleSetFlex}, {"flexBasis", YGNodeStyleSetFlexBasis},
      {"flexGrow", YGNodeStyleSetFlexGrow}, {"flexShrink", YGNodeStyleSetFlexShrink},
      {"aspectRatio", YGNodeStyleSetAspectRatio}};
  if ([value isKindOfClass:NSNumber.class]) {
    const float n = [value floatValue];
    if (key.starts_with("padding")) YGNodeStyleSetPadding(node, sides.at(key.substr(7)), n);
    else if (key.starts_with("margin")) YGNodeStyleSetMargin(node, sides.at(key.substr(6)), n);
    else if (gutters.contains(key)) YGNodeStyleSetGap(node, gutters.at(key), n);
    else if (key == "start") YGNodeStyleSetPosition(node, YGEdgeStart, n);
    else if (key == "end") YGNodeStyleSetPosition(node, YGEdgeEnd, n);
    else if (key == "top") YGNodeStyleSetPosition(node, YGEdgeTop, n);
    else if (key == "bottom") YGNodeStyleSetPosition(node, YGEdgeBottom, n);
    else points.at(key)(node, n);
    return;
  }
  const string word = [value UTF8String];
  if (key == "backgroundColor") return; // Paint only. It cannot affect the Yoga tree.
  if (key == "flexDirection") YGNodeStyleSetFlexDirection(node, directions.at(word));
  else if (key == "alignItems") YGNodeStyleSetAlignItems(node, align.at(word));
  else if (key == "alignSelf") YGNodeStyleSetAlignSelf(node, align.at(word));
  else if (key == "alignContent") YGNodeStyleSetAlignContent(node, align.at(word));
  else if (key == "justifyContent") YGNodeStyleSetJustifyContent(node, justify.at(word));
  else if (key == "direction" && word == "rtl") YGNodeStyleSetDirection(node, YGDirectionRTL);
  else if (key == "position" && word == "absolute") YGNodeStyleSetPositionType(node, YGPositionTypeAbsolute);
  else if (key == "flexWrap" && word == "wrap") YGNodeStyleSetFlexWrap(node, YGWrapWrap);
  else if (key == "boxSizing" && word == "content-box") YGNodeStyleSetBoxSizing(node, YGBoxSizingContentBox);
  else if (key == "width" && word.ends_with("%")) YGNodeStyleSetWidthPercent(node, [value floatValue]);
  else if (key == "height" && word.ends_with("%")) YGNodeStyleSetHeightPercent(node, [value floatValue]);
  else if (key == "flexBasis" && word.ends_with("%")) YGNodeStyleSetFlexBasisPercent(node, [value floatValue]);
  else throw std::invalid_argument(key + ": " + word);
}

static YGNodeRef build(YGConfigRef config, NSDictionary *view) {
  YGNodeRef node = YGNodeNewWithConfig(config);
  NSDictionary *style = view[@"style"];
  for (NSString *key in style) setStyle(node, key.UTF8String, style[key]);
  for (NSDictionary *child in view[@"children"]) {
    YGNodeInsertChild(node, build(config, child), YGNodeGetChildCount(node));
  }
  return node;
}

static void collect(YGNodeRef node, NSMutableArray *boxes, float x, float y) {
  x += YGNodeLayoutGetLeft(node);
  y += YGNodeLayoutGetTop(node);
  [boxes addObject:@[@(x), @(y), @(YGNodeLayoutGetWidth(node)), @(YGNodeLayoutGetHeight(node))]];
  for (size_t i = 0; i < YGNodeGetChildCount(node); ++i) collect(YGNodeGetChild(node, i), boxes, x, y);
}

int main() {
  @autoreleasepool {
    NSData *input = NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile;
    NSDictionary *views = [NSJSONSerialization JSONObjectWithData:input options:0 error:nullptr];
    if (!views.count) return 1;
    YGConfigRef config = YGConfigNew();
    YGConfigSetErrata(config, YGErrataAll); // Fabric's default layout conformance.
    YGConfigSetPointScaleFactor(config, 0); // Compare logical boxes before pixel snapping.
    NSMutableDictionary *result = [NSMutableDictionary dictionary];
    for (NSString *key in views) {
      YGNodeRef root = build(config, views[key]);
      YGNodeCalculateLayout(root, YGUndefined, YGUndefined, YGDirectionLTR);
      NSMutableArray *boxes = [NSMutableArray array];
      collect(root, boxes, 0, 0);
      result[key] = boxes;
      YGNodeFreeRecursive(root);
    }
    YGConfigFree(config);
    NSData *data = [NSJSONSerialization dataWithJSONObject:result options:0 error:nullptr];
    if (!data) return 1;
    [NSFileHandle.fileHandleWithStandardOutput writeData:data];
  }
}
