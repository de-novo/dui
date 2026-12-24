package dui.host;

import android.content.Context;
import android.view.View;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * One kind of case: a view in several sets of the model's states, and what a model has to say to
 * describe it. The id of a case is {@code <kind>[.<variant>][-<size>][-<form>][-<state>...]}.
 */
final class Spec {
  /** Makes the view in the states. */
  interface Build {
    View in(Context context, Set<String> states);
  }

  final String kind;
  final String source;
  final Build build;
  String variant;
  String size;
  String form;
  List<List<String>> states = List.of(List.of());
  final Map<String, Object> texts = new LinkedHashMap<>();
  final Map<String, Number> numbers = new LinkedHashMap<>();
  final Map<String, List<Object>> slots = new LinkedHashMap<>();
  boolean starting;
  boolean followed;
  /** The id of the view inside that takes the states, instead of the whole. */
  Integer touched;
  Integer width;
  Integer height;
  Integer top;
  /** The elements of the model with the facts of the toolkit, where no other input says them. */
  Map<String, Object> tree;

  Spec(String kind, String source, Build build) {
    this.kind = kind;
    this.source = source;
    this.build = build;
  }

  Spec variant(String name) {
    variant = name;
    return this;
  }

  Spec size(String name) {
    size = name;
    return this;
  }

  /** What tells the case from another one of the same kind, variant and size. */
  Spec form(String name) {
    form = name;
    return this;
  }

  /** One case per argument, each with states separated by commas; an empty one is at rest. */
  Spec states(String... each) {
    states = new ArrayList<>();
    for (String one : each) states.add(one.isEmpty() ? List.of() : List.of(one.split(",")));
    return this;
  }

  Spec text(String name, Object text) {
    texts.put(name, text);
    return this;
  }

  Spec number(String name, Number value) {
    numbers.put(name, value);
    return this;
  }

  /** Puts pieces into a slot: texts, or the pieces of {@link Piece}. */
  Spec slot(String name, Object... pieces) {
    slots.put(name, List.of(pieces));
    return this;
  }

  /** The end of the view's movement starts another one, which the picture waits for. */
  Spec followed() {
    followed = true;
    return this;
  }

  /** The states are those of one part, which the model names in the number {@code touched-NAME}. */
  Spec touched(String name, int id) {
    touched = id;
    form = form == null ? name : form + "-" + name;
    return number("touched-" + name, 1);
  }

  /** An endless movement is drawn at its start, not half way through. */
  Spec starting() {
    starting = true;
    return this;
  }

  /** The size in dp that the application gives the view, as a container would. */
  Spec given(Integer width, Integer height) {
    this.width = width;
    this.height = height;
    return this;
  }

  /** How far the control starts below the edge of the picture, which holds more than the control. */
  Spec below(int top) {
    this.top = top;
    return this;
  }

  Spec tree(Map<String, Object> elements) {
    tree = elements;
    return this;
  }

  String id(List<String> states) {
    List<String> words = new ArrayList<>();
    words.add(variant == null ? kind : kind + "." + variant);
    if (size != null) words.add(size);
    if (form != null) words.add(form);
    words.addAll(states);
    return String.join("-", words);
  }
}
