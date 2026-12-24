// The text of an event stream (HTML, "server-sent events"): events out of the parts it comes in.

export type StreamEvent = { type: string; data: string; lastEventId: string };

export class EventStreamParser {
  /** The time the server wants before a new connection, in milliseconds. */
  reconnectionTime: number | null = null;
  lastEventId = "";
  #rest = "";
  #start = true;
  #afterReturn = false;
  #type = "";
  #data = "";
  #id = "";

  /** The events that `text` completes. An event without its empty line is not one yet. */
  push(text: string): StreamEvent[] {
    let input = text;
    if (this.#start && input) {
      this.#start = false;
      if (input.startsWith("\uFEFF")) input = input.slice(1);
    }
    // A line feed that belongs to the carriage return at the end of the last part.
    if (this.#afterReturn && input) {
      if (input.startsWith("\n")) input = input.slice(1);
      this.#afterReturn = false;
    }
    if (input.endsWith("\r")) this.#afterReturn = true;
    const lines = (this.#rest + input).split(/\r\n|\n|\r/);
    this.#rest = lines.pop() ?? "";
    return lines.flatMap((line) => this.#line(line));
  }

  #line(line: string): StreamEvent[] {
    if (line === "") return this.#dispatch();
    if (line.startsWith(":")) return [];
    const colon = line.indexOf(":");
    const field = colon < 0 ? line : line.slice(0, colon);
    const value = colon < 0 ? "" : line.slice(colon + 1).replace(/^ /, "");
    if (field === "event") this.#type = value;
    else if (field === "data") this.#data += `${value}\n`;
    else if (field === "id" && !value.includes("\0")) this.#id = value;
    else if (field === "retry" && /^[0-9]+$/.test(value)) this.reconnectionTime = Number(value);
    return [];
  }

  #dispatch(): StreamEvent[] {
    const [type, data] = [this.#type, this.#data];
    [this.#type, this.#data] = ["", ""];
    this.lastEventId = this.#id;
    return data === ""
      ? []
      : [{ type: type || "message", data: data.slice(0, -1), lastEventId: this.#id }];
  }

  /** The connection ended: what was not completed is dropped, the last id stays. */
  reset() {
    [this.#rest, this.#type, this.#data] = ["", "", ""];
    [this.#start, this.#afterReturn] = [true, false];
  }
}
