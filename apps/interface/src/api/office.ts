// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / api / office
//  Talks to the Office server this page came from.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Source } from "./source";

async function call<T>(path: string, body?: unknown): Promise<T> {
  const response = await fetch(`./api/${path}`, {
    method: body === undefined ? "GET" : "POST",
    // The server asks for this header because another website cannot add it.
    headers: { "x-bazus": "1", ...(body === undefined ? {} : { "content-type": "application/json" }) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const answer = await response.json().catch(() => ({}));
  if (response.status === 401 && path === "sign-in") throw new Error("That name and password do not match.");
  if (!response.ok) throw new Error(answer.error ?? "The server did not answer.");
  return answer as T;
}

export const source: Source = {
  label: null,
  canTravel: false,
  office: {
    me: () =>
      call<{ name: string }>("me").then(
        (me) => me.name,
        () => null,
      ),
    signIn: (name, password) => call("sign-in", { name, password }),
    signOut: () => call("sign-out", {}),
    overview: () => call("office"),
    pc: (name) => call(`pc/${encodeURIComponent(name)}`),
  },
};
