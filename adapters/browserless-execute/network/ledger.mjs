// The record of what the application requested and what answered it. An entry leaves it only when the
// page aborts a request that nothing answered.

export const network = { answered: [], pending: [], failed: [] };
