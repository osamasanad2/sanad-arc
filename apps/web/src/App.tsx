type ProjectPreview = {
  name: string;
  status: string;
  elementCount: number;
};

const PROJECT: ProjectPreview = {
  name: 'Sanad Arc — Preview',
  status: 'static shell (no engineering functionality)',
  elementCount: 0,
};

export default function App(): JSX.Element {
  return (
    <div className="min-h-screen bg-slate-50 text-slate-900">
      <header className="border-b border-slate-200 bg-white px-6 py-4">
        <h1 className="text-xl font-semibold">Sanad Arc</h1>
        <p className="text-sm text-slate-500">
          Web shell preview — static content only. No engineering functionality implemented.
        </p>
      </header>
      <main className="max-w-2xl mx-auto px-6 py-8">
        <section className="border rounded-lg p-6 bg-white">
          <h2 className="text-lg font-medium mb-2">Project Preview</h2>
          <dl className="grid grid-cols-2 gap-2 text-sm">
            <dt className="text-slate-500">Name</dt>
            <dd className="font-mono">{PROJECT.name}</dd>
            <dt className="text-slate-500">Status</dt>
            <dd>{PROJECT.status}</dd>
            <dt className="text-slate-500">Element Count</dt>
            <dd className="font-mono">{PROJECT.elementCount}</dd>
          </dl>
          <p className="mt-4 text-xs text-slate-500">
            This shell is static preview content. It does not connect to the Rust command bus,
            performs no engineering calculations, and stores no project data.
          </p>
        </section>
      </main>
      <footer className="border-t border-slate-200 mt-auto px-6 py-4 text-xs text-slate-500">
        Sanad Arc — planned unified engineering platform. Preview only.
      </footer>
    </div>
  );
}
