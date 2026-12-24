/**
 * Welcome screen — shown on first launch.
 * Two actions: New Project, Open Project.
 */

import { open } from '@tauri-apps/plugin-dialog';
import { open as openInBrowser } from '@tauri-apps/plugin-shell';
import { loadProject, getProjectConfig } from '../ipc/commands';
import { useProjectStore } from '../store/projectStore';
import { useUpdaterStore } from '../store/updaterStore';
import { PROJECT_FILE_EXTENSIONS } from '../projectFile';
import type { AppError } from '../types';

const TTO_URL = 'https://tto.ozyegin.edu.tr/';

interface WelcomeProps {
  onNewProject: () => void;
}

export function Welcome({ onNewProject }: WelcomeProps) {
  const setSummary = useProjectStore((s) => s.setSummary);
  const setProjectConfig = useProjectStore((s) => s.setProjectConfig);
  const setProjectPath = useProjectStore((s) => s.setProjectPath);
  const setDirty = useProjectStore((s) => s.setDirty);
  const setScreen = useProjectStore((s) => s.setScreen);
  const setGlobalError = useProjectStore((s) => s.setGlobalError);
  const setLoading = useProjectStore((s) => s.setLoading);

  const updateResult = useUpdaterStore((s) => s.result);
  const updateCurrentVersion = useUpdaterStore((s) => s.currentVersion);
  const checkForUpdates = useUpdaterStore((s) => s.checkForUpdates);

  const handleOpen = async () => {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'M2-EU Budgeter File', extensions: PROJECT_FILE_EXTENSIONS }],
      });
      if (!path || typeof path !== 'string') return;

      setLoading(true);
      const summary = await loadProject(path);
      const config = await getProjectConfig();
      setSummary(summary);
      setProjectConfig(config);
      setProjectPath(path);
      setDirty(false);
      setScreen('review-export');
    } catch (err) {
      setGlobalError(err as AppError);
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="welcome-screen">
      <div className="welcome-card">
        <div className="welcome-logo">🇪🇺</div>
        <h1 className="welcome-title">M2-EU Budgeter</h1>
        <p className="welcome-subtitle">
          EU Grant Budget Preparation<br />
          Made simple, for any Horizon Europe action
        </p>

        <div className="welcome-actions">
          <button className="btn btn--primary btn--lg" onClick={onNewProject}>
            ✦ New Project
          </button>
          <button className="btn btn--ghost btn--lg" onClick={handleOpen}>
            📂 Open Project…
          </button>
        </div>

        <p className="welcome-hint">
          .budget files are saved locally on your computer.<br />
          Your data never leaves this device.
        </p>

        <div className="welcome-update-check">
          <button
            className="btn btn--ghost btn--sm"
            onClick={checkForUpdates}
            disabled={updateResult === 'checking'}
          >
            {updateResult === 'checking' ? 'Checking…' : '🔄 Check for Updates'}
          </button>
          {updateResult === 'up-to-date' && (
            <span className="welcome-update-status">
              You're up to date{updateCurrentVersion ? ` (v${updateCurrentVersion})` : ''}.
            </span>
          )}
          {updateResult === 'error' && (
            <span className="welcome-update-status welcome-update-status--error">
              Couldn't check for updates. Check your internet connection and try again.
            </span>
          )}
        </div>
      </div>

      <p className="welcome-footer">
        Developed by the{' '}
        <a
          href={TTO_URL}
          onClick={(e) => { e.preventDefault(); openInBrowser(TTO_URL); }}
        >
          OzU TTO
        </a>{' '}
        Grants Team
        <span className="welcome-footer-sub">Özyeğin University · Technology Transfer Office</span>
      </p>
    </div>
  );
}
