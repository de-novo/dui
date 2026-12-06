import { Link } from "react-router";

export function LoginPage() {
  return (
    <main className="mx-auto max-w-md p-8">
      <div className="fixture-panel p-6">
        <h1 className="text-xl font-semibold">Sign in</h1>
        <p className="mt-2 text-sm text-slate-600">Continue to your operations workspace.</p>
        <div className="mt-4 flex gap-3 text-sm">
          <Link to="/workspace" className="text-brand underline">
            Enter workspace
          </Link>
          <Link to="/reset-password">Reset password</Link>
        </div>
      </div>
    </main>
  );
}

export function SignupPage() {
  return (
    <main className="mx-auto max-w-md p-8">
      <div className="fixture-panel p-6">
        <h1 className="text-xl font-semibold">Create account</h1>
        <Link to="/login" className="mt-4 inline-block text-sm text-brand underline">
          Back to sign in
        </Link>
      </div>
    </main>
  );
}

export function ResetPasswordPage() {
  return (
    <main className="mx-auto max-w-md p-8">
      <div className="fixture-panel p-6">
        <h1 className="text-xl font-semibold">Reset password</h1>
        <Link to="/login" className="mt-4 inline-block text-sm text-brand underline">
          Return to sign in
        </Link>
      </div>
    </main>
  );
}

export function StatusPage() {
  return (
    <main className="mx-auto max-w-2xl p-8">
      <div className="fixture-panel p-6">
        <h1 className="text-xl font-semibold">System status</h1>
        <p className="mt-2 text-sm text-slate-600">All regional workers are healthy.</p>
      </div>
    </main>
  );
}
