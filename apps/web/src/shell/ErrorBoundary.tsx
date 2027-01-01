// SA-102: top-level error boundary (audit: App.tsx had none, so a
// render throw blanked the whole program). Shows a bilingual,
// recoverable message; the saved project in localStorage is not
// touched. First seam of the App.tsx decomposition.
import { Component, type ErrorInfo, type ReactNode } from 'react';

type Props = { children: ReactNode };
type State = { error: Error | null };

export default class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error('Sanad Arc render error', error, info.componentStack);
  }

  render(): ReactNode {
    if (!this.state.error) return this.props.children;
    const ar = window.localStorage.getItem('sanad-arc:lang') === 'ar';
    return (
      <div dir={ar ? 'rtl' : 'ltr'} style={{
        minHeight: '100vh', display: 'grid', placeItems: 'center',
        padding: 24, fontFamily: 'system-ui, sans-serif',
      }}>
        <div style={{ maxWidth: 560 }}>
          <h1>{ar ? 'حدث خطأ في الواجهة' : 'Interface error'}</h1>
          <p>{ar
            ? 'توقفت الواجهة عن العرض، لكن مشروعك المحفوظ محلياً لم يُمس. أعد التحميل للمتابعة.'
            : 'The interface stopped rendering, but your locally saved project was not touched. Reload to continue.'}</p>
          <button type="button" onClick={() => window.location.reload()}>
            {ar ? 'إعادة التحميل' : 'Reload'}
          </button>
          <details style={{ marginTop: 16 }}>
            <summary>{ar ? 'تفاصيل تقنية' : 'Technical details'}</summary>
            <pre style={{ whiteSpace: 'pre-wrap' }}>
              {String(this.state.error.stack ?? this.state.error)}
            </pre>
          </details>
        </div>
      </div>
    );
  }
}
