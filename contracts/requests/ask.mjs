// Ask CMO and LinkedIn: read the thread, submit a question and validate empty input.
export default async function (api) {
  for (const agent of ["social", "cmo"]) {
    await api.call("GET", `/api/ask/${agent}`, { expect: 200 });
    // No AI key: askOf supplies its local not-connected response.
    await api.call("POST", `/api/ask/${agent}`, { body: { message: "What should Acme Test review next?" }, expect: 200 });
    await api.call("POST", `/api/ask/${agent}`, { body: {}, expect: 400 });
  }
  await api.call("GET", "/api/ask/missing", { expect: 404 });
  await api.call("POST", "/api/ask/missing", { body: {}, expect: 404 });
}
