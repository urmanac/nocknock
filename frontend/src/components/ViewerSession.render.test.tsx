import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { ViewerSessionView } from './ViewerSession';

describe('ViewerSessionView', () => {
  it('signed out: the idle interval, one sign-in button, and no refresh button', () => {
    const html = renderToStaticMarkup(<ViewerSessionView signedIn={false} activeSeconds={300} idleSeconds={1800} />);
    expect(html).toContain('Not signed in: the chain is read every 30 minutes.');
    expect(html).toContain('Sign in with wallet');
    expect(html).toContain('It sends no transaction');
    expect(html).toContain('30 days from your last visit');
    expect(html).not.toContain('Refresh now');
    expect(html).not.toContain('Sign out');
  });

  it('signed in: the short interval, refresh and sign-out, and no sign-in button', () => {
    const html = renderToStaticMarkup(
      <ViewerSessionView signedIn address="0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266" activeSeconds={300} idleSeconds={1800} />,
    );
    expect(html).toContain('Signed in: the chain is read every 5 minutes while this page is on screen.');
    expect(html).toContain('Refresh now');
    expect(html).toContain('Sign out 0xf39f…2266');
    expect(html).not.toContain('Sign in with wallet');
  });

  it('shows the quiet check and a message, and disables the buttons while busy', () => {
    const html = renderToStaticMarkup(
      <ViewerSessionView signedIn busy="refreshing" quiet="Checked 6 minutes ago: nothing moved." message="The refresh did not complete: boom" />,
    );
    expect(html).toContain('Checked 6 minutes ago: nothing moved.');
    expect(html).toContain('Reading the chain…');
    expect(html).toContain('The refresh did not complete: boom');
    expect((html.match(/disabled=""/g) ?? []).length).toBe(2);
    const signing = renderToStaticMarkup(<ViewerSessionView signedIn={false} busy="signing" />);
    expect(signing).toContain('Waiting for the wallet…');
  });
});
