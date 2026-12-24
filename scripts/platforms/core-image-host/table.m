// Asks Core Image which filter each typed maker gives, which input each typed property sets and
// what each key constant says, and writes them as JSON. Nothing is taken from a name: a property
// counts only when setting it changed that input and no other.
//
// core-image-rules.mjs builds and runs it. It writes `names.h` from the SDK's headers, with
// `MAKER(selector, protocol)` for each typed maker, `KEY(constant)` for each key and
// `COLOR(property)` for each constant color.
#import <CoreImage/CoreImage.h>
#import <CoreImage/CIFilterBuiltins.h>
#import <objc/runtime.h>

// Calls the setter of a property of the type `type` with a value unlike the one it has.
static BOOL change(CIFilter *filter, SEL setter, NSString *type, NSString *getter) {
  IMP call = [filter methodForSelector:setter];
  SEL get = NSSelectorFromString(getter);
#define OBJECT(name, made) if ([type hasPrefix:@"T@\"" name "\""]) return ((void (*)(id, SEL, id))call)(filter, setter, made), YES;
#define NUMBER(code, kind, made) if ([type hasPrefix:@"T" code]) { kind before = ((kind (*)(id, SEL))[filter methodForSelector:get])(filter, get); return ((void (*)(id, SEL, kind))call)(filter, setter, made), YES; }
#define STRUCTURE(kind, made) if ([type hasPrefix:@"T{" #kind]) return ((void (*)(id, SEL, kind))call)(filter, setter, made), YES;
  OBJECT("CIImage", [CIImage imageWithColor:CIColor.redColor])
  OBJECT("CIColor", ([CIColor colorWithRed:0.123 green:0.234 blue:0.345]))
  OBJECT("CIVector", ([CIVector vectorWithX:0.123 Y:0.234]))
  OBJECT("NSData", [@"dui" dataUsingEncoding:NSUTF8StringEncoding])
  OBJECT("NSString", @"H")
  OBJECT("NSAttributedString", [[NSAttributedString alloc] initWithString:@"dui"])
  NUMBER("f", float, before + 0.25f)
  NUMBER("d", double, before + 0.25)
  NUMBER("B", bool, !before)
  NUMBER("q", NSInteger, before + 1)
  STRUCTURE(CGPoint, CGPointMake(0.123, 0.234))
  STRUCTURE(CGRect, CGRectMake(1.5, 2.5, 3.5, 4.5))
  STRUCTURE(CGAffineTransform, CGAffineTransformMake(1.5, 0.25, 0.5, 2, 3, 4))
  return NO;
}

static NSDictionary *inputs(CIFilter *filter) {
  NSMutableDictionary *all = [NSMutableDictionary new];
  for (NSString *key in filter.inputKeys) all[key] = [filter valueForKey:key] ?: NSNull.null;
  return all;
}

// The one input that setting `property` changes.
static NSString *inputOf(SEL maker, objc_property_t property) {
  CIFilter *filter = [CIFilter.class performSelector:maker];
  NSString *name = @(property_getName(property));
  SEL setter = NSSelectorFromString([NSString stringWithFormat:@"set%@%@:", [name substringToIndex:1].uppercaseString, [name substringFromIndex:1]]);
  NSDictionary *before = inputs(filter);
  if (![filter respondsToSelector:setter] || !change(filter, setter, @(property_getAttributes(property)), name)) return nil;
  NSString *found = nil;
  NSDictionary *after = inputs(filter);
  for (NSString *key in after) {
    if ([after[key] isEqual:before[key]]) continue;
    if (found) return nil;
    found = key;
  }
  return found;
}

static void properties(Protocol *protocol, SEL maker, NSMutableDictionary *fields, NSMutableSet *open) {
  unsigned count = 0;
  objc_property_t *list = protocol_copyPropertyList(protocol, &count);
  for (unsigned at = 0; at < count; at++) {
    NSString *usr = [NSString stringWithFormat:@"c:objc(pl)%s(py)%s", protocol_getName(protocol), property_getName(list[at])];
    NSString *key = inputOf(maker, list[at]);
    if (!key) [open addObject:usr];
    else if (fields[usr] && ![fields[usr] isEqual:key]) [open addObject:usr];
    else fields[usr] = key;
  }
  free(list);
  Protocol *__unsafe_unretained *parents = protocol_copyProtocolList(protocol, &count);
  for (unsigned at = 0; at < count; at++)
    if (strcmp(protocol_getName(parents[at]), "CIFilter") != 0) properties(parents[at], maker, fields, open);
  free(parents);
}

int main(void) {
  @autoreleasepool {
    NSMutableDictionary *makers = [NSMutableDictionary new], *fields = [NSMutableDictionary new], *keys = [NSMutableDictionary new], *colors = [NSMutableDictionary new];
    NSMutableSet *open = [NSMutableSet new];
    void (^maker)(SEL, Protocol *) = ^(SEL selector, Protocol *protocol) {
      NSString *usr = [@"c:objc(cs)CIFilter(cm)" stringByAppendingString:NSStringFromSelector(selector)];
      CIFilter *filter = [CIFilter respondsToSelector:selector] ? [CIFilter.class performSelector:selector] : nil;
      if (!filter) return [open addObject:usr];
      makers[usr] = filter.name;
      properties(protocol, selector, fields, open);
    };
#define MAKER(method, inputs_) maker(@selector(method), @protocol(inputs_));
#define KEY(constant) keys[@"c:@" #constant] = constant;
#define COLOR(name) { CIColor *one = CIColor.name; colors[@"c:objc(cs)CIColor(cpy)" #name] = @[ @(one.red), @(one.green), @(one.blue), @(one.alpha) ]; }
#include "names.h"
    NSDictionary *all = @{ @"makers": makers, @"filters": [[CIFilter filterNamesInCategories:nil] sortedArrayUsingSelector:@selector(compare:)], @"inputs": fields, @"keys": keys, @"colors": colors, @"unread": [open.allObjects sortedArrayUsingSelector:@selector(compare:)] };
    NSData *json = [NSJSONSerialization dataWithJSONObject:all options:NSJSONWritingSortedKeys error:nil];
    fwrite(json.bytes, 1, json.length, stdout);
  }
  return 0;
}
