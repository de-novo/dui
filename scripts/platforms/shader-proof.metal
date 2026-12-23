#include <metal_stdlib>
#include <SwiftUI/SwiftUI_Metal.h>
using namespace metal;

[[stitchable]] half4 duotone(float2 place, half4 color, half4 dark, half4 light) {
  half tone = dot(color.rgb, half3(0.2126, 0.7152, 0.0722));
  return half4(mix(dark.rgb * color.a, light.rgb * color.a, tone), color.a);
}

[[stitchable]] float2 wave(float2 place, float time, float2 size) {
  return float2(place.x + size.x * sin(6.2831853 * (place.y / size.y + time)), place.y);
}

[[stitchable]] half4 split(float2 place, SwiftUI::Layer layer, float distance, float4 bounds) {
  float shift = distance * (2 * place.y / bounds.w - 1);
  half4 here = layer.sample(place);
  half4 left = layer.sample(place - float2(shift, 0));
  half4 right = layer.sample(place + float2(shift, 0));
  return half4(left.r, here.g, right.b, max(here.a, max(left.a, right.a)));
}

[[stitchable]] half4 stamp(float2 place, float4 bounds, texture2d<half> picture) {
  constexpr sampler near(address::repeat, filter::nearest);
  return picture.sample(near, (place - bounds.xy) / bounds.zw);
}

[[stitchable]] half4 slope(float2 place, float4 bounds) {
  return half4(half3(0.3 + 0.02 * (place.x - bounds.x) / bounds.z), 1);
}

[[stitchable]] half4 checks(float2 place, float side) {
  float2 cell = floor(place / side);
  bool odd = fmod(cell.x + cell.y, 2) != 0;
  return odd ? half4(0.1, 0.5, 0.4, 1) : half4(0.5, 0.45, 0.4, 0.5);
}
