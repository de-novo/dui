// Each live HTTP response passes decoded DOM strings to the Rust parser.
// Copy the returned units before the next call reuses its output buffer.
import { putUnits, readUnits, rules } from "../worker-rules.mts";

export type StreamEvent = { type: string; data: string; lastEventId: string };

export class EventStreamParser {
  readonly #handle = rules.dui_stream_start();

  get reconnectionTime(): number | null {
    const value = rules.dui_stream_retry(this.#handle);
    return value === -1 ? null : value;
  }

  get lastEventId(): string {
    const length = rules.dui_stream_last_id(this.#handle);
    return readUnits(rules.dui_stream_result(), length);
  }

  push(text: string): StreamEvent[] {
    putUnits(text);
    const length = rules.dui_stream_push(this.#handle);
    return JSON.parse(readUnits(rules.dui_stream_result(), length));
  }

  reset() {
    rules.dui_stream_reset(this.#handle);
  }

  close() {
    rules.dui_stream_close(this.#handle);
  }
}
