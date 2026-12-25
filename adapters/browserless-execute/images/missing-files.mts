// Pictures on the application's own address that no file of a static build answers.
//
// A static host sends "not found" or its start page for such an address, and both make a picture
// fail. That holds only for a build without a server of its own, which the host proves, and not
// for an address that dui made up itself by answering a request of the page.
import { assetPrefix, state } from "../host/artifacts.mjs";
import type { RequestFacts } from "../network/request-facts.mjs";
import { executedOrigin } from "../network/served-resources.mjs";
import { isWrittenAnswer } from "../network/declared-answer.mts";
import { network } from "../network/ledger.mjs";
import { answerValues, MADE_UP, namesValue, NO_FILE } from "./address-values.mts";

export type MissingFile = { fails: boolean; reason: string };

/** Whether the page can have the address from an answer that it received and no server gave. */
function comesFromMockedAnswer(address: string): boolean {
  const mocked = network.answered.some(
    (fact) =>
      fact.source === "declared" && (fact.type === "fetch" || fact.type === "XMLHttpRequest"),
  );
  if (!mocked) return false;
  const written = Object.values(state.environment?.resources ?? state.resources ?? {})
    .flat()
    .filter(isWrittenAnswer);
  return [...answerValues(written.map(({ body }) => body))].some((value) =>
    namesValue(address, value),
  );
}

/**
 * What a picture gets that nothing answered, where the build itself decides that. `written` is the
 * address as the page wrote it and `absolute` is where the request goes.
 */
export function missingFile(
  written: string,
  absolute: string | null,
  facts: RequestFacts,
): MissingFile | null {
  if (state._duiStaticFiles !== true || assetPrefix !== undefined || absolute === null) return null;
  if (facts.method !== "GET" || new URL(absolute).origin !== executedOrigin()) return null;
  return comesFromMockedAnswer(written)
    ? { fails: false, reason: MADE_UP }
    : { fails: true, reason: NO_FILE };
}
