// A dimension or a fraction in a compiled Android resource is a complex value: a 24-bit mantissa
// whose radix keeps 23, 15, 7 or no bits after the point, picked by the magnitude of the number
// (Res_value in ResTable::stringToFloat, frameworks/base libs/androidfw/ResourceTypes.cpp:
// https://android.googlesource.com/platform/frameworks/base/+/main/libs/androidfw/ResourceTypes.cpp).
// So "110%" is read as 1.0999756. The code is dui's own.
import { prepare } from "./motion-table.mjs";

export const complexOf = (value, scale = 1) => prepare("complex", { value, scale });
