/**
 * The Welcome screen credits the team that built the app and links to the
 * OzU TTO site. The link must open in the system browser via the Tauri
 * shell plugin — a plain <a href> would try to navigate the app's own
 * webview away from the UI.
 */

import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { Welcome } from './Welcome';

const openInBrowser = vi.fn();

vi.mock('@tauri-apps/plugin-shell', () => ({
  open: (url: string) => openInBrowser(url),
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('../ipc/commands', () => ({
  loadProject: vi.fn(),
  getProjectConfig: vi.fn(),
}));

describe('Welcome footer', () => {
  beforeEach(() => openInBrowser.mockReset());

  it('credits the OzU TTO Grants Team', () => {
    render(<Welcome onNewProject={() => {}} />);
    const footer = document.querySelector('.welcome-footer');
    expect(footer).not.toBeNull();
    expect(footer!.textContent).toBe(
      'Developed by the OzU TTO Grants TeamÖzyeğin University · Technology Transfer Office',
    );
    expect(footer!.querySelector('.welcome-footer-sub')!.textContent).toBe(
      'Özyeğin University · Technology Transfer Office',
    );
  });

  it('opens the TTO site in the system browser, not the app webview', () => {
    render(<Welcome onNewProject={() => {}} />);
    const link = screen.getByText('OzU TTO');
    expect(link.getAttribute('href')).toBe('https://tto.ozyegin.edu.tr/');

    const notPrevented = fireEvent.click(link);
    expect(notPrevented).toBe(false); // default navigation was cancelled
    expect(openInBrowser).toHaveBeenCalledWith('https://tto.ozyegin.edu.tr/');
  });
});
