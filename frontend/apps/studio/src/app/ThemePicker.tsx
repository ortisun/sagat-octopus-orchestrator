import { Monitor, Moon, Sun } from 'lucide-react';
import { useEffect, useState } from 'react';

export function ThemePicker() {
  const [theme, setTheme] = useState('system');
  const Icon = theme === 'light' ? Sun : theme === 'dark' ? Moon : Monitor;
  useEffect(() => {
    const root = document.documentElement;
    if (theme !== 'system') root.dataset['theme'] = theme;
    return () => { delete root.dataset['theme']; };
  }, [theme]);

  return (
    <label className="shell-theme shell-tool" title={`Theme: ${theme}`}>
      <Icon size={17} aria-hidden="true" />
      <select aria-label="Theme" value={theme} onChange={(event) => setTheme(event.target.value)}>
        <option value="system">System</option>
        <option value="light">Light</option>
        <option value="dark">Dark</option>
      </select>
    </label>
  );
}
