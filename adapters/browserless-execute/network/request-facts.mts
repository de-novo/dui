// What the files of the host know about a request.
export { elementRequestFacts, ineligibleRemoteRequestReason } from "../host/page-objects.mts";

export type RequestFacts = {
  method: string;
  mode: string;
  credentials: string;
  hasAuthorHeaders: boolean;
  hasBody: boolean;
  explicitCredentials: boolean;
  graphql?: { query: string; operationName: string | null };
  graphqlBody?: string;
};
