package dui.host;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** One movement: what was given, what each column of its frames is, and the frames. */
record Take(String name, Map<String, Object> given, List<String> columns, List<double[]> frames) {
  private static final double PRECISION = 1000;

  static Take of(String name, Map<String, Object> given, String columns, List<double[]> frames) {
    return new Take(name, given, List.of(("time " + columns).split(" ")), frames);
  }

  Map<String, Object> described() {
    Map<String, Object> described = new LinkedHashMap<>();
    described.put("given", given);
    described.put("columns", columns);
    described.put("frames", frames.stream().map(row -> java.util.Arrays.stream(row).mapToObj(value -> Math.round(value * PRECISION) / PRECISION).toList()).toList());
    return described;
  }
}
