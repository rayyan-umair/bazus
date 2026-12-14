// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / SignIn
//  The only page that works without knowing who you are.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import { source } from "../api";

export function SignIn({ done }: { done: () => void }) {
  const [problem, setProblem] = useState<string>();
  const [busy, setBusy] = useState(false);

  const signIn = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setBusy(true);
    try {
      await source.office!.signIn(String(form.get("name")), String(form.get("password")));
      done();
    } catch (error) {
      setProblem((error as Error).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="glass sign-in" onSubmit={signIn}>
      <h1>Sign in to your office</h1>
      <div className="field">
        <label htmlFor="name">Name</label>
        <input id="name" name="name" autoComplete="username" required autoFocus />
      </div>
      <div className="field">
        <label htmlFor="password">Password</label>
        <input id="password" name="password" type="password" autoComplete="current-password" required />
      </div>
      {problem && <p role="alert">{problem}</p>}
      <button type="submit" className="button main" disabled={busy}>
        {busy ? "Signing in" : "Sign in"}
      </button>
    </form>
  );
}
